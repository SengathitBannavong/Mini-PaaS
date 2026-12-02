use std::sync::Arc;

use axum::extract::{Json, Path, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::control::auth::{self, COOKIE};
use crate::control::deploy::{self, AppState, DeployReq, DeployRes};

pub fn app(state: Arc<AppState>) -> axum::Router {
    axum::Router::new()
        .route("/apps", get(list_apps))
        .route("/apps/{host}/deploy", post(deploy_handler))
        // route_layer: only the routes above need auth
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .route("/login", post(login))
        .route("/logout", post(logout))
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

async fn deploy_handler(
    State(s): State<Arc<AppState>>,
    Path(host): Path<String>,
    Json(req): Json<DeployReq>,
) -> Result<Json<DeployRes>, (StatusCode, String)> {
    let host = host.to_ascii_lowercase();
    // host goes into a Docker label filter and the Routing table: keep it a plain domain name
    // host name allow only "a-z . -"
    if host.is_empty()
        || !host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
    {
        return Err((StatusCode::BAD_REQUEST, format!("bad host {host:?}")));
    }
    // spawn: hyper drops the handler future on client disconnect; a deploy must not stop half-way
    tokio::spawn(deploy::deploy(s, host, req))
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}
