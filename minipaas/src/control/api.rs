use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Json, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use futures_util::{Stream, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_stream::wrappers::BroadcastStream;

use crate::control::auth::{self, COOKIE};
use crate::control::db;
use crate::control::deploy::{self, AppState, DeployReq};

pub fn app(state: Arc<AppState>) -> axum::Router {
    axum::Router::new()
        .route("/apps", get(list_apps))
        .route("/apps/{host}/deploy", post(deploy_handler))
        .route("/deployments", get(history))
        .route("/events", get(events))
        // route_layer: only the routes above need auth
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .route("/login", post(login))
        .route("/logout", post(logout))
        // everything else: the React UI, no login needed (its data calls need one)
        .fallback(ui)
        .layer(middleware::from_fn(log_request))
        .with_state(state)
}

/// API key (CI, CLI) or a logged-in session cookie (browser)
async fn require_auth(
    State(s): State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Result<Response, StatusCode> {
    let session = req
        .headers()
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(auth::token_from_cookie)
        .is_some_and(|t| s.sessions.valid(t));

    // Fast path
    if session {
        return Ok(next.run(req).await);
    }

    // API key check
    let got = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    // constant-time: don't leak how many leading bytes matched
    let ok = got.len() == s.api_key.len()
        && got
            .bytes()
            .zip(s.api_key.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if ok {
        Ok(next.run(req).await)
    } else {
        Err(StatusCode::UNAUTHORIZED)
    }
}

/// Routing table as JSON: host, health path, replicas and whether each is Ready
async fn list_apps(State(s): State<Arc<AppState>>) -> Json<Value> {
    let apps: Vec<Value> = s
        .router
        .all_routes()
        .iter()
        .map(|r| {
            let replicas: Vec<Value> = r
                .get_backends()
                .iter()
                .map(|b| json!({ "url": b.url, "ready": b.healthy }))
                .collect();
            json!({ "host": r.host, "health_path": r.health_path, "replicas": replicas })
        })
        .collect();
    Json(Value::Array(apps))
}

#[derive(Deserialize)]
struct LoginReq {
    password: String,
}

/// Browser login: check the admin password, set an HttpOnly session cookie
async fn login(State(s): State<Arc<AppState>>, Json(req): Json<LoginReq>) -> Response {
    let Some(hash) = s.admin_hash.clone() else {
        return (
            StatusCode::NOT_FOUND,
            "login disabled: set MINIPAAS_ADMIN_HASH",
        )
            .into_response();
    };
    // argon2 is slow on purpose: keep it off the async threads
    let ok = tokio::task::spawn_blocking(move || auth::verify_password(&hash, &req.password))
        .await
        .unwrap_or(false);
    if !ok {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let token = s.sessions.create();
    // SameSite=Strict: other sites can't send it (CSRF). Add `; Secure` once served over HTTPS.
    let cookie = format!("{COOKIE}={token}; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, cookie)]).into_response()
}

async fn logout(State(s): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Some(t) = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .and_then(auth::token_from_cookie)
    {
        s.sessions.remove(t);
    }
    let clear = format!("{COOKIE}=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0");
    (StatusCode::NO_CONTENT, [(header::SET_COOKIE, clear)]).into_response()
}

/// ui/dist (`npm run build`), copied into the binary at compile time:
/// the UI is always the version of the API it was built with.
/// Debug builds read ui/dist from disk instead, so a rebuild of the UI shows without `cargo build`.
#[derive(rust_embed::Embed)]
#[folder = "ui/dist/"]
#[allow_missing = true]
struct Ui;

async fn ui(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    // unknown path -> index.html, so a reload on a client-side route still opens the app
    let (path, file) = match Ui::get(path) {
        Some(f) => (path, f),
        None => match Ui::get("index.html") {
            Some(f) => ("index.html", f),
            None => {
                return (
                    StatusCode::NOT_FOUND,
                    "UI not built: cd ui && npm run build",
                )
                    .into_response();
            }
        },
    };
    // Vite puts a content hash in every name under assets/: cache those forever, never index.html
    let cache = if path.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache"
    };
    let mime = file.metadata.mimetype().to_string();
    (
        [
            (header::CONTENT_TYPE, mime),
            (header::CACHE_CONTROL, cache.to_string()),
        ],
        file.data,
    )
        .into_response()
}

/// Same format as the router's LoggingMiddleware, tagged [api]. Never logs headers (API key).
async fn log_request(req: Request, next: Next) -> Response {
    let (method, path) = (req.method().clone(), req.uri().path().to_string());
    let start = std::time::Instant::now();
    let now = || chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    println!("[{}] [api] --> {method} {path}", now());
    let res = next.run(req).await;
    println!(
        "[{}] [api] <-- {} {method} {path} ({:.2}ms)",
        now(),
        res.status(),
        start.elapsed().as_secs_f64() * 1000.0
    );
    res
}

#[derive(Deserialize)]
struct DeployQuery {
    /// true = answer when the Deployment has finished (bench, CI); default: answer 202 at once
    #[serde(default)]
    wait: bool,
}

async fn deploy_handler(
    State(s): State<Arc<AppState>>,
    Path(host): Path<String>,
    Query(q): Query<DeployQuery>,
    Json(req): Json<DeployReq>,
) -> Response {
    let host = host.to_ascii_lowercase();
    // host goes into a Docker label filter and the Routing table: keep it a plain domain name
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return (StatusCode::BAD_REQUEST, format!("bad host {host:?}")).into_response();
    }

    let (id, handle) = match deploy::start(s, host, req) {
        Ok(Some(running)) => running,
        Ok(None) => return (StatusCode::CONFLICT, "another deploy is running").into_response(),
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };

    if !q.wait {
        return (StatusCode::ACCEPTED, Json(json!({ "id": id }))).into_response();
    }

    match handle.await {
        Ok(Ok(res)) => Json(res).into_response(),
        Ok(Err(e)) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Last 50 Deployments, newest first
async fn history(State(s): State<Arc<AppState>>) -> Result<Json<Vec<Value>>, (StatusCode, String)> {
    db::recent(&s.db.lock().unwrap(), 50)
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

/// Live Deployment progress (Server-Sent Events), one JSON object per event
async fn events(
    State(s): State<Arc<AppState>>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    // a listener that falls too far behind skips the missed events (Err(Lagged)) instead of failing
    let stream = BroadcastStream::new(s.events.subscribe())
        .filter_map(|msg| async move { msg.ok().map(|json| Ok(Event::default().data(json))) });
    Sse::new(stream).keep_alive(KeepAlive::default())
}
