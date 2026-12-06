use std::convert::Infallible;
use std::sync::Arc;

use axum::extract::{Json, Path, Query, Request, State};
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use bollard::plugin::{ContainerSummary, ContainerSummaryStateEnum};
use futures_util::{Stream, StreamExt};
use serde::Deserialize;
use serde_json::{Value, json};
use tokio_stream::wrappers::BroadcastStream;

use crate::control::auth::{self, COOKIE};
use crate::control::deploy::{self, AppState, DeployReq};
use crate::control::{db, docker};

pub fn app(state: Arc<AppState>) -> axum::Router {
    axum::Router::new()
        .route("/apps", get(list_apps))
        .route("/apps/{host}", get(get_app).delete(delete_app))
        .route("/apps/{host}/deploy", post(deploy_handler))
        .route("/deployments", get(history))
        .route("/deployments/{id}", get(get_deployment))
        .route("/deployments/{id}/logs", get(deployment_logs))
        .route("/deployments/{id}/events", get(deployment_events))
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

/// Every App: its Route (Replicas + Ready), the serving Version, env names, last Deployment
async fn list_apps(State(s): State<Arc<AppState>>) -> Json<Value> {
    // Docker down: still show the Routes, without Version details
    let cs = docker::list(&s.docker, None).await.unwrap_or_default();
    Json(
        s.router
            .all_routes()
            .iter()
            .map(|r| app_json(&s, r, &cs))
            .collect(),
    )
}

/// One App, 404 if it has no Route
async fn get_app(State(s): State<Arc<AppState>>, Path(host): Path<String>) -> Response {
    let host = host.to_ascii_lowercase();
    let Some(r) = s.router.find_route(&host) else {
        return (StatusCode::NOT_FOUND, "no such app").into_response();
    };
    let cs = docker::list(&s.docker, Some(&host))
        .await
        .unwrap_or_default();
    Json(app_json(&s, &r, &cs)).into_response()
}

fn app_json(s: &AppState, r: &crate::router::Route, cs: &[ContainerSummary]) -> Value {
    let mine: Vec<ContainerSummary> = cs
        .iter()
        .filter(|c| deploy::label(c, "minipaas.host").as_deref() == Some(r.host.as_str()))
        .cloned()
        .collect();
    let c = deploy::serving(&mine);
    let replicas: Vec<Value> = r
        .get_backends()
        .iter()
        .map(|b| json!({ "url": b.url, "ready": b.healthy }))
        .collect();
    let db = s.db.lock().unwrap();
    json!({
        "host": r.host,
        "health_path": r.health_path,
        "replicas": replicas,
        "port": c.and_then(|c| deploy::label(c, "minipaas.port")).and_then(|p| p.parse::<u16>().ok()),
        "env_keys": c.map(deploy::env_keys).unwrap_or_default(),
        "current": db::current(&db, &r.host).ok().flatten(),
        "last": db::recent(&db, 1, Some(&r.host)).ok().and_then(|v| v.into_iter().next()),
    })
}

/// Remove an App: its Route, then all its containers. Requests in flight on it are cut.
async fn delete_app(State(s): State<Arc<AppState>>, Path(host): Path<String>) -> Response {
    let host = host.to_ascii_lowercase();
    if !valid_host(&host) {
        return (StatusCode::BAD_REQUEST, format!("bad host {host:?}")).into_response();
    }
    // a Deployment would recreate what we remove
    let Ok(_guard) = s.deploy_lock.try_lock() else {
        return (StatusCode::CONFLICT, "a deploy is running").into_response();
    };
    let cs = match docker::list(&s.docker, Some(&host)).await {
        Ok(cs) => cs,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let route = s.router.remove_route(&host);
    if route.is_none() && cs.is_empty() {
        return (StatusCode::NOT_FOUND, "no such app").into_response();
    }
    for id in cs.iter().filter_map(|c| c.id.as_deref()) {
        if let Err(e) = docker::remove(&s.docker, id).await {
            return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response();
        }
    }
    println!("  [apps] removed {host} ({} containers)", cs.len());
    record_removal(&s, &host, &cs);
    StatusCode::NO_CONTENT.into_response()
}

/// Keep the removal in the history. Not sent over SSE: a live `removed` step would read as a running deploy
fn record_removal(s: &AppState, host: &str, cs: &[ContainerSummary]) {
    let db = s.db.lock().unwrap();
    let cur = db::current(&db, host).ok().flatten();
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let r = db::Removal {
        host,
        image: cur
            .as_ref()
            .and_then(|d| d["image"].as_str())
            .unwrap_or("-"),
        digest: cur.as_ref().and_then(|d| d["digest"].as_str()),
        replicas: cs
            .iter()
            .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
            .count(),
        at: &at,
        detail: &format!("containers removed: {}", cs.len()),
    };
    if let Err(e) = db::removed(&db, &r) {
        eprintln!("  [apps] record removal of {host}: {e}");
    }
}

/// Host goes into a Docker label filter and the Routing table: keep it a plain domain name
fn valid_host(host: &str) -> bool {
    !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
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
    if !valid_host(&host) {
        return (StatusCode::BAD_REQUEST, format!("bad host {host:?}")).into_response();
    }
    if let Err(e) = deploy::check_env(&req.env) {
        return (StatusCode::BAD_REQUEST, e).into_response();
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

#[derive(Deserialize)]
struct HistoryQuery {
    host: Option<String>,
}

/// Last 50 Deployments, newest first; `?host=` = only that App's
async fn history(
    State(s): State<Arc<AppState>>,
    Query(q): Query<HistoryQuery>,
) -> Result<Json<Vec<Value>>, (StatusCode, String)> {
    let host = q.host.map(|h| h.to_ascii_lowercase());
    db::recent(&s.db.lock().unwrap(), 50, host.as_deref())
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
}

#[derive(Deserialize)]
struct LogsQuery {
    lines: Option<usize>,
    /// "start" = first lines; anything else = last lines
    from: Option<String>,
}

/// Container log of a Deployment's Replicas, read from Docker on request; never stored.
/// Failed Deployments keep their containers stopped until the next deploy of the host, so this still works.
async fn deployment_logs(
    State(s): State<Arc<AppState>>,
    Path(id): Path<i64>,
    Query(q): Query<LogsQuery>,
) -> Response {
    let n = q.lines.unwrap_or(50).clamp(1, 500);
    let from_end = q.from.as_deref() != Some("start");
    let cs = match docker::of_deployment(&s.docker, id).await {
        Ok(cs) => cs,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    if cs.is_empty() {
        let msg = "no containers left for this Deployment (replaced by a newer one, or removed)";
        return (StatusCode::NOT_FOUND, msg).into_response();
    }
    let mut out = Vec::new();
    for c in &cs {
        let cid = c.id.as_deref().unwrap_or_default();
        let lines = match docker::logs(&s.docker, cid, n, from_end).await {
            Ok(l) => l,
            Err(e) => vec![format!("(cannot read the log: {e})")],
        };
        out.push(json!({
            "container": &cid[..cid.len().min(12)],
            "status": c.status,          // e.g. "Up 3 minutes", "Exited (1) 10 seconds ago"
            "lines": lines,
        }));
    }
    Json(out).into_response()
}

/// One Deployment, 404 if unknown
async fn get_deployment(State(s): State<Arc<AppState>>, Path(id): Path<i64>) -> Response {
    match db::get(&s.db.lock().unwrap(), id) {
        Ok(Some(d)) => Json(d).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "no such deployment").into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Recorded progress log of one Deployment (same objects as /events), oldest first
async fn deployment_events(
    State(s): State<Arc<AppState>>,
    Path(id): Path<i64>,
) -> Result<Json<Vec<Value>>, (StatusCode, String)> {
    db::events(&s.db.lock().unwrap(), id)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::SocketAddr;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Control plane on a random port with an in-memory db; Docker is never called
    struct Api {
        addr: SocketAddr,
        key: String,
        s: Arc<AppState>,
    }

    impl Api {
        async fn spawn() -> Api {
            let key = "k".repeat(32);
            let s = Arc::new(AppState {
                router: Arc::new(crate::router::Router::new()),
                docker: bollard::Docker::connect_with_local_defaults().unwrap(), // lazy: no connect here
                deploy_lock: Default::default(),
                events: tokio::sync::broadcast::channel(16).0,
                api_key: key.clone(),
                admin_hash: None,
                sessions: Default::default(),
                db: std::sync::Mutex::new(db::open(":memory:").unwrap()),
            });
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let addr = listener.local_addr().unwrap();
            tokio::spawn(axum::serve(listener, app(s.clone())).into_future());
            Api { addr, key, s }
        }

        /// Request with the right API key and a deploy body
        async fn call(&self, line: &str) -> u16 {
            let body = r#"{"image":"x:1"}"#;
            self.send(line, Some(&self.key), body).await.0
        }

        /// `line` = "GET /path": one HTTP/1.1 request over a fresh connection -> (status, body)
        async fn send(&self, line: &str, key: Option<&str>, body: &str) -> (u16, String) {
            let auth = key
                .map(|k| format!("Authorization: Bearer {k}\r\n"))
                .unwrap_or_default();
            let req = format!(
                "{line} HTTP/1.1\r\nHost: t\r\n{auth}Content-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let mut c = tokio::net::TcpStream::connect(self.addr).await.unwrap();
            c.write_all(req.as_bytes()).await.unwrap();
            let mut res = String::new();
            c.read_to_string(&mut res).await.unwrap();
            let status = res[9..12].parse().unwrap();
            (status, res.split_once("\r\n\r\n").unwrap().1.to_string())
        }

        async fn get(&self, path: &str) -> (u16, String) {
            self.send(&format!("GET {path}"), Some(&self.key), "").await
        }
    }

    #[tokio::test]
    async fn needs_the_api_key() {
        let api = Api::spawn().await;
        let wrong = "x".repeat(32);
        assert_eq!(api.send("GET /deployments", None, "").await.0, 401);
        assert_eq!(api.send("GET /deployments", Some(&wrong), "").await.0, 401);
        assert_eq!(api.call("GET /deployments").await, 200);
        // login is off without MINIPAAS_ADMIN_HASH
        let pw = r#"{"password":"x"}"#;
        assert_eq!(api.send("POST /login", None, pw).await.0, 404);
    }

    #[tokio::test]
    async fn refuses_bad_host_and_bad_env_name() {
        let api = Api::spawn().await;
        // host goes into a Docker label filter: only a-z 0-9 . -
        assert_eq!(api.call("POST /apps/a_b/deploy").await, 400);
        assert_eq!(api.call("DELETE /apps/a_b").await, 400);
        // env names go to Docker as KEY=VALUE: a bad name is refused before anything starts
        let bad_env = r#"{"image":"x:1","env":{"A-B":"1"}}"#;
        let key = Some(api.key.as_str());
        assert_eq!(
            api.send("POST /apps/a.localhost/deploy", key, bad_env)
                .await,
            (400, "bad env name \"A-B\"".into())
        );
    }

    #[tokio::test]
    async fn deploy_and_delete_get_409_while_a_deploy_runs() {
        let api = Api::spawn().await;
        // no queue: the second one is refused at once
        let held = api.s.deploy_lock.clone().try_lock_owned().unwrap();
        assert_eq!(api.call("POST /apps/a.localhost/deploy").await, 409);
        assert_eq!(api.call("DELETE /apps/a.localhost").await, 409);
        drop(held);
        assert_eq!(api.call("GET /apps/none.localhost").await, 404);
    }

    #[tokio::test]
    async fn records_the_progress_log() {
        let api = Api::spawn().await;
        // bug: the log lived only in SSE, a reload lost it. emit must record it, in order
        let id = db::start(&api.s.db.lock().unwrap(), "a.localhost", "x:1", 1).unwrap();
        let d = deploy::Deployment {
            s: &api.s,
            id,
            host: "a.localhost",
        };
        d.emit("pulling", "x:1");
        d.emit("failed", "boom");
        let (status, body) = api.get(&format!("/deployments/{id}/events")).await;
        assert_eq!(status, 200);
        let log: Vec<Value> = serde_json::from_str(&body).unwrap();
        let steps: Vec<&str> = log.iter().map(|e| e["step"].as_str().unwrap()).collect();
        assert_eq!(steps, ["pulling", "failed"]);
        assert_eq!(log[1]["detail"], "boom");
        assert!(log[0]["at"].as_str().unwrap().ends_with('Z'));
    }

    #[tokio::test]
    async fn history_per_deployment_and_per_app() {
        let api = Api::spawn().await;
        let id = db::start(&api.s.db.lock().unwrap(), "a.localhost", "x:1", 1).unwrap();
        db::start(&api.s.db.lock().unwrap(), "b.localhost", "y:1", 1).unwrap();
        assert_eq!(api.get(&format!("/deployments/{id}")).await.0, 200);
        assert_eq!(api.get("/deployments/999").await.0, 404);
        let (_, body) = api.get("/deployments?host=A.localhost").await;
        let rows: Vec<Value> = serde_json::from_str(&body).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["host"], "a.localhost");
    }
}
