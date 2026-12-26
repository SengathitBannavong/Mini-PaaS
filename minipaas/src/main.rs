mod cli;
mod control;
mod router;

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;

use crate::control::deploy::AppState;
use crate::router::middleware::headers::AddHeadersMiddleware;
use crate::router::middleware::logging::LoggingMiddleware;
use crate::router::middleware::{MiddlewarePipeline, RequestContext};
use crate::router::proxy::{ProxyRequest, ProxyResponse};
use crate::router::{InFlight, Router, health, proxy};

struct Gateway {
    router: Arc<Router>,
    pipeline: MiddlewarePipeline,
    client: proxy::HttpClient,
}

#[tokio::main]
async fn main() -> Result<(), control::docker::Error> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("serve") => {}
        // `echo -n 'password' | minipaas hash-password` -> value for MINIPAAS_ADMIN_HASH
        Some("hash-password") => return print_password_hash(),
        Some(_) => std::process::exit(cli::main(&args).await),
    }
    let router = Arc::new(Router::new());
    let state = app_state(router.clone())?;

    println!("Starting health checks...");
    health::start_health_checks(router.clone(), 10);

    let gateway = Arc::new(Gateway {
        router,
        pipeline: pipeline(),
        client: proxy::new_client(),
    });

    let addr = SocketAddr::from(([127, 0, 0, 1], 3000));
    let listener = TcpListener::bind(addr).await?;
    println!("Reverse proxy API Gateway listening on http://{}", addr);

    let api_addr = SocketAddr::from(([127, 0, 0, 1], 3001));
    let api_listener = TcpListener::bind(api_addr).await?;
    println!("Control plane API listening on http://{}", api_addr);

    println!("Rebuilding routes from running containers...");
    control::deploy::recover(&state).await?;

    tokio::spawn(serve(listener, gateway));
    axum::serve(api_listener, control::api::app(state)).await?;
    Ok(())
}

fn print_password_hash() -> Result<(), control::docker::Error> {
    let mut pw = String::new();
    std::io::stdin().read_line(&mut pw)?;
    println!(
        "{}",
        control::auth::hash_password(pw.trim_end_matches(['\r', '\n']))
    );
    Ok(())
}

/// Control plane state from the MINIPAAS_* environment variables
fn app_state(router: Arc<Router>) -> Result<Arc<AppState>, control::docker::Error> {
    let api_key = std::env::var("MINIPAAS_API_KEY").unwrap_or_default();
    if api_key.len() < 32 {
        return Err("set MINIPAAS_API_KEY (at least 32 chars, e.g. `openssl rand -hex 32`)".into());
    }
    let db_path = std::env::var("MINIPAAS_DB").unwrap_or_else(|_| "minipaas.db".to_string());
    let state = AppState {
        router,
        docker: bollard::Docker::connect_with_local_defaults()?,
        deploy_lock: Default::default(),
        events: tokio::sync::broadcast::channel(256).0,
        api_key,
        admin_hash: std::env::var("MINIPAAS_ADMIN_HASH").ok(),
        sessions: Default::default(),
        db: std::sync::Mutex::new(control::db::open(&db_path)?),
    };
    if state.admin_hash.is_none() {
        println!(
            "Browser login disabled: set MINIPAAS_ADMIN_HASH (value from `minipaas hash-password`)"
        );
    }
    Ok(Arc::new(state))
}

fn pipeline() -> MiddlewarePipeline {
    let mut pipeline = MiddlewarePipeline::new();
    if std::env::var_os("MINIPAAS_ACCESS_LOG").is_some() {
        pipeline.add(Box::new(LoggingMiddleware));
    }
    pipeline.add(Box::new(
        AddHeadersMiddleware::new()
            .add_request_header("X-Gateway", "reverse-proxy")
            .add_response_header("X-Powered-By", "ReverseProxy/0.1"),
    ));
    pipeline
}

/// Pause after a failed accept, so running out of files does not become a busy loop
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

async fn serve(listener: TcpListener, gateway: Arc<Gateway>) {
    loop {
        let (stream, peer) = match listener.accept().await {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("  [router] accept: {e}");
                tokio::time::sleep(ACCEPT_RETRY).await;
                continue;
            }
        };
        let io = TokioIo::new(stream);
        let gateway = gateway.clone();

        tokio::task::spawn(async move {
            if let Err(err) = http1::Builder::new()
                .serve_connection(
                    io,
                    service_fn(move |req| {
                        let gateway = gateway.clone();
                        async move { handle_request(req, &gateway, peer.ip()).await }
                    }),
                )
                .await
            {
                eprintln!("Error serving connection: {:?}", err);
            }
        });
    }
}

async fn handle_request(
    req: Request<hyper::body::Incoming>,
    gateway: &Gateway,
    client_ip: std::net::IpAddr,
) -> Result<ProxyResponse, hyper::Error> {
    let ctx = RequestContext {
        client_ip: client_ip.to_string(),
        start_time: std::time::Instant::now(),
        _origin: req
            .headers()
            .get("Origin")
            .and_then(|v| v.to_str().ok())
            .map(String::from),
    };

    let host = req
        .headers()
        .get(hyper::header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();

    let (parts, body) = req.into_parts();
    let req = Request::from_parts(parts, body.boxed());
    let response = match gateway.pipeline.process_request(req, &ctx) {
        Ok(req) => forward(gateway, &host, req, client_ip).await?,
        Err(response) => response,
    };
    Ok(gateway.pipeline.process_response(response, &ctx))
}

/// Route by Host, pick a Ready Replica and proxy to it: 404 no Route, 503 no Ready Replica
async fn forward(
    gateway: &Gateway,
    host: &str,
    req: ProxyRequest,
    client_ip: std::net::IpAddr,
) -> Result<ProxyResponse, hyper::Error> {
    let Some(route) = gateway.router.find_route(host) else {
        return Ok(text(404, "404 Not Found"));
    };
    let Some(backend) = route.next_backend() else {
        return Ok(text(
            503,
            "503 Service Unavailable\nAll backends are unhealthy.\n",
        ));
    };
    let guard = InFlight::new(&backend);
    let res = proxy::forward_request(&gateway.client, req, &backend, client_ip).await?;
    // the guard lives in the body: In-flight until its last byte is sent
    Ok(res.map(|body| {
        body.map_frame(move |frame| {
            let _ = &guard;
            frame
        })
        .boxed()
    }))
}

fn text(status: u16, body: &'static str) -> ProxyResponse {
    let body = Full::new(Bytes::from(body))
        .map_err(|never| match never {})
        .boxed();
    Response::builder().status(status).body(body).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body_util::Empty;
    use tokio::net::TcpStream;

    /// Backend that answers "<name> <uri> <cookie>" so the test can see what reached it.
    async fn spawn_backend(name: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                tokio::spawn(http1::Builder::new().serve_connection(
                    TokioIo::new(stream),
                    service_fn(move |req: Request<hyper::body::Incoming>| async move {
                        let cookie = req
                            .headers()
                            .get("cookie")
                            .and_then(|v| v.to_str().ok())
                            .unwrap_or("")
                            .to_string();
                        let body = format!("{name} {} {cookie}", req.uri());
                        Ok::<_, hyper::Error>(Response::new(Full::new(Bytes::from(body))))
                    }),
                ));
            }
        });
        format!("http://{addr}")
    }

    /// Send GET `path` with `Host: host` and a cookie through the gateway.
    async fn get(gateway: SocketAddr, host: &str, path: &str) -> (u16, String) {
        let stream = TcpStream::connect(gateway).await.unwrap();
        let (mut sender, conn) = hyper::client::conn::http1::handshake(TokioIo::new(stream))
            .await
            .unwrap();
        tokio::spawn(conn);
        let req = Request::get(path)
            .header(hyper::header::HOST, host)
            .header("cookie", "a=1")
            .body(Empty::<Bytes>::new())
            .unwrap();
        let res = sender.send_request(req).await.unwrap();
        let status = res.status().as_u16();
        let body = res.into_body().collect().await.unwrap().to_bytes();
        (status, String::from_utf8(body.to_vec()).unwrap())
    }

    #[tokio::test]
    async fn routes_by_host_and_swaps_at_runtime() {
        let blue = spawn_backend("blue").await;
        let green = spawn_backend("green").await;

        let router = Arc::new(Router::new());
        router.set_route("app.localhost", "/", vec![blue.as_str()]);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let gateway = Gateway {
            router: router.clone(),
            pipeline: MiddlewarePipeline::new(),
            client: proxy::new_client(),
        };
        tokio::spawn(serve(listener, Arc::new(gateway)));

        // Host is matched ignoring case and port; path, query and cookie reach the backend untouched
        assert_eq!(
            get(addr, "App.Localhost:3000", "/api/users?q=1").await,
            (200, "blue /api/users?q=1 a=1".to_string())
        );

        // Unknown host
        assert_eq!(get(addr, "nope.localhost", "/").await.0, 404);

        // Swap while running: the next request goes to green
        router.set_route("app.localhost", "/", vec![green.as_str()]);
        assert_eq!(get(addr, "app.localhost", "/").await.1, "green / a=1");
    }

    /// The file limit is per process, so the real test runs in a child process with a low one
    #[test]
    fn router_survives_running_out_of_files() {
        let status = std::process::Command::new("sh")
            .args([
                "-c",
                "ulimit -n 64 && exec \"$0\" --ignored --exact tests::out_of_files_child",
            ])
            .arg(std::env::current_exe().unwrap())
            .status()
            .unwrap();
        assert!(status.success());
    }

    #[tokio::test]
    #[ignore = "started by router_survives_running_out_of_files"]
    async fn out_of_files_child() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let gateway = Gateway {
            router: Arc::new(Router::new()),
            pipeline: pipeline(),
            client: proxy::new_client(),
        };
        tokio::spawn(serve(listener, Arc::new(gateway)));

        let mut open = Vec::new();
        while let Ok(conn) = TcpStream::connect(addr).await {
            open.push(conn);
            assert!(open.len() < 64, "the file limit is not in force");
        }
        tokio::time::sleep(ACCEPT_RETRY * 2).await;
        drop(open);
        tokio::time::sleep(ACCEPT_RETRY * 2).await;

        assert_eq!(get(addr, "none.localhost", "/").await.0, 404);
    }
}
