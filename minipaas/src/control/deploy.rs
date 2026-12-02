use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bollard::Docker;
use bollard::plugin::{ContainerSummary, ContainerSummaryStateEnum};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::control::db;
use crate::control::docker::{self, Error, Replica};
use crate::router::{Backend, Route, Router, health};

/// Everything the control plane shares between request
pub struct AppState {
    pub router: Arc<Router>,
    pub docker: Docker,
    /// one Deployment at a time across all Apps (a second one gets 409)
    pub deploy_lock: Arc<tokio::sync::Mutex<()>>,
    /// progress of Deployments as Json lines, streamed to the UI over SSE
    pub events: tokio::sync::broadcast::Sender<String>,
    pub api_key: String,
    /// argon2 PHC string of the admin password, None = browser login disabled
    pub admin_hash: Option<String>,
    pub sessions: crate::control::auth::Sessions,
    /// std Mutex: lock only for one query, never across an .await
    pub db: Mutex<Connection>,
}

#[derive(Deserialize)]
pub struct DeployReq {
    pub image: String,
    pub port: Option<u16>,
    pub health_path: Option<String>,
    pub replicas: Option<u8>,
    /// Environment of every Replica. Often holds secrets: never stored, logged or sent over SSE
    pub env: Option<BTreeMap<String, String>>,
}

/// {"KEY": "v"} -> ["KEY=v"] for Docker. Names: letter or _, then letters, digits, _
pub fn env_list(env: &Option<BTreeMap<String, String>>) -> Result<Vec<String>, String> {
    let Some(env) = env else { return Ok(Vec::new()) };
    env.iter()
        .map(|(k, v)| {
            let ok = k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
                && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if ok { Ok(format!("{k}={v}")) } else { Err(format!("bad env name {k:?}")) }
        })
        .collect()
}

#[derive(Serialize)]
pub struct DeployRes {
    pub digest: String,
    pub replicas: Vec<String>,
    /// How long each step took, to explain the Route-effective time
    pub pull_ms: u128,
    pub start_ms: u128,
    pub ready_ms: u128,
    pub drain_ms: u128,
    /// In-flight requests on blue still running when the 30s drain limit hit
    pub cut: usize,
}

pub type Running = (i64, tokio::task::JoinHandle<Result<DeployRes, Error>>);

impl AppState {
    /// Record how Deployment `id` is going and tell SSE listeners (nobody listening is fine)
    pub fn emit(&self, id: i64, host: &str, step: &str, detail: &str) {
        let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        if let Err(e) = db::add_event(&self.db.lock().unwrap(), id, &at, step, detail) {
            eprintln!("  [deploy] record event of #{id}: {e}");
        }
        let msg = serde_json::json!({ "id": id, "host": host, "step": step, "detail": detail, "at": at });
        let _ = self.events.send(msg.to_string());
    }
}

/// Start a Deployment in its own task and return its id at once.
/// None = another Deployment is running (the API answers 409).
pub fn start(s: Arc<AppState>, host: String, req: DeployReq) -> Result<Option<Running>, Error> {
    let Ok(guard) = s.deploy_lock.clone().try_lock_owned() else {
        return Ok(None);
    };
    let id = db::start(
        &s.db.lock().unwrap(),
        &host,
        &req.image,
        req.replicas.unwrap_or(1),
    )?;
    // own task: a client that disconnects must not stop a deploy half-way
    let handle = tokio::spawn(async move {
        let _guard = guard; // held until this Deployment ends
        let res = run(&s, id, &host, req).await;
        let err = res.as_ref().err().map(|e| e.to_string());
        if let Err(e) = db::finish(&s.db.lock().unwrap(), id, err.as_deref()) {
            eprintln!("  [deploy] record finish of #{id}: {e}");
        }
        match &err {
            None => s.emit(id, &host, "succeeded", ""),
            Some(e) => s.emit(id, &host, "failed", e),
        }
        res
    });
    Ok(Some((id, handle)))
}

/// pull -> start green -> wait Ready -> swap Route -> drain blue (<= 30s) -> remove blue
async fn run(s: &AppState, id: i64, host: &str, req: DeployReq) -> Result<DeployRes, Error> {
    let host = host.to_string();
    let health_path = req.health_path.unwrap_or_else(|| "/".to_string());
    let n = req.replicas.unwrap_or(1).max(1);
    let env = env_list(&req.env)?;
    let t = Instant::now();

    // blue = what runs now (listed before green exists)
    let blue: Vec<String> = docker::list(&s.docker, Some(&host))
        .await?
        .into_iter()
        .filter_map(|c| c.id)
        .collect();

    s.emit(id, &host, "pulling", &req.image);
    let spec = docker::pull(&s.docker, &req.image, req.port).await?;
    db::set_digest(&s.db.lock().unwrap(), id, &spec.digest)?;
    let pull_ms = t.elapsed().as_millis();
    let t = Instant::now();
    s.emit(id, &host, "starting", &spec.digest);

    let mut green: Vec<Replica> = Vec::new();
    for _ in 0..n {
        match docker::start_replica(&s.docker, &host, &health_path, &spec, &env).await {
            Ok(r) => green.push(r),
            Err(e) => {
                remove_all(&s.docker, green.iter().map(|r| r.id.as_str())).await;
                return Err(e);
            }
        }
    }

    let start_ms = t.elapsed().as_millis();
    let t = Instant::now();

    let urls: Vec<&str> = green.iter().map(|r| r.url.as_str()).collect();
    s.emit(id, &host, "waiting_ready", &urls.join(", "));
    if !wait_ready(&urls, &health_path).await {
        remove_all(&s.docker, green.iter().map(|r| r.id.as_str())).await;
        return Err(format!("not Ready within 60s: GET {health_path} on {urls:?}").into());
    }
    let ready_ms = t.elapsed().as_millis();

    // blue's Route as requests see it now: its Replicas carry the In-flight counters
    let old_routes = s.router.find_route(&host);
    s.router.set_route(&host, &health_path, urls.clone()); // Swap here
    s.emit(id, &host, "draining", "traffic is on the new Version");
    let t = Instant::now();
    let cut = match old_routes {
        // bench controls
        Some(old) => match std::env::var("MINIPAAS_DRAIN").as_deref() {
            Ok("none") => old.in_flight(), // remove blue right now after the swap
            Ok("fixed") => {
                // fixed wait
                tokio::time::sleep(Duration::from_secs(3)).await;
                old.in_flight()
            }
            _ => drain(&old, Duration::from_secs(30)).await,
        },
        None => 0,
    };
    let drain_ms = t.elapsed().as_millis();

    remove_all(&s.docker, blue.iter().map(String::as_str)).await;
    println!(
        "  [deploy] {host}: pull {pull_ms} ms, start {start_ms} ms, ready {ready_ms} ms, drain {drain_ms} ms, cut {cut}"
    );

    Ok(DeployRes {
        digest: spec.digest,
        replicas: urls.iter().map(|u| u.to_string()).collect(),
        pull_ms,
        start_ms,
        ready_ms,
        drain_ms,
        cut,
    })
}

/// Draining: wait until blue has no in-flight requests, at most `limit`
/// Returns how many were still running at the limit (they are cut and count as Failed requests).
async fn drain(old: &Route, limit: Duration) -> usize {
    let deadline = Instant::now() + limit;
    loop {
        // Sleep first: a request that picked blue just before the swap gets time to register
        // 50ms polling
        tokio::time::sleep(Duration::from_millis(50)).await;
        let n = old.in_flight();
        if n == 0 || Instant::now() >= deadline {
            return n;
        }
    }
}

/// Ready = every replica answers `path` with 2xx; checked every 100 ms, give up after 60 s
async fn wait_ready(urls: &[&str], path: &str) -> bool {
    let backends: Vec<Backend> = urls.iter().map(|u| Backend::new(u)).collect();
    let all = async {
        let mut one_try = false;
        loop {
            let checks = backends
                .iter()
                .map(|b| health::check_backend(&b.host, b.port, path));
            if futures_util::future::join_all(checks)
                .await
                .into_iter()
                .all(|ok| ok)
            {
                return;
            }
            if !one_try {
                println!("deploy: {:?} not completed on first try", urls);
                one_try = true;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(60), all)
        .await
        .is_ok()
}

/// Rebuild the routing table from running containers
/// Per host: keep the Version of the newest running container, remove everything else.
pub async fn recover(s: &AppState) -> Result<(), Error> {
    let mut by_host: HashMap<String, Vec<ContainerSummary>> = HashMap::new();

    for c in docker::list(&s.docker, None).await? {
        if let Some(host) = label(&c, "minipaas.host") {
            by_host.entry(host).or_default().push(c);
        }
    }

    for (host, mut cs) in by_host {
        cs.sort_by_key(|c| std::cmp::Reverse(c.created));
        let running = |c: &ContainerSummary| c.state == Some(ContainerSummaryStateEnum::RUNNING);

        // image_id is the same for every container of one digest
        let version = cs
            .iter()
            .find(|c| running(c))
            .and_then(|c| c.image_id.clone());
        let (keep, old): (Vec<_>, Vec<_>) = cs
            .into_iter()
            .partition(|c| running(c) && c.image_id == version);

        remove_all(&s.docker, old.iter().filter_map(|c| c.id.as_deref())).await;

        let mut urls = Vec::new();
        for c in &keep {
            let port = label(c, "minipaas.port").and_then(|p| p.parse().ok());
            if let (Some(id), Some(port)) = (c.id.as_deref(), port) {
                urls.extend(docker::url_of(&s.docker, id, port).await);
            }
        }

        if let Some(first) = keep.first()
            && !urls.is_empty()
        {
            let path = label(first, "minipaas.health_path").unwrap_or_else(|| "/".to_string());
            s.router
                .set_route(&host, &path, urls.iter().map(String::as_str).collect());
        }
    }

    Ok(())
}

fn label(c: &ContainerSummary, key: &str) -> Option<String> {
    c.labels.as_ref()?.get(key).cloned()
}

async fn remove_all(docker: &Docker, ids: impl Iterator<Item = &str>) {
    for id in ids {
        if let Err(e) = docker::remove(docker, id).await {
            eprintln!("  [deploy] remove {id}: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_list_formats_and_rejects_bad_names() {
        let env = |pairs: &[(&str, &str)]| {
            Some(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
        };
        assert_eq!(env_list(&None), Ok(vec![]));
        assert_eq!(
            env_list(&env(&[("POSTGRES_PASSWORD", "a=b c"), ("_X1", "")])),
            Ok(vec!["POSTGRES_PASSWORD=a=b c".to_string(), "_X1=".to_string()])
        );
        for bad in ["", "1X", "A-B", "A B", "A=B"] {
            assert!(env_list(&env(&[(bad, "v")])).is_err(), "{bad:?} must be rejected");
        }
    }
}
