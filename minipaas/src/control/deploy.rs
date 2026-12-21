use std::collections::{BTreeMap, HashMap};
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use bollard::Docker;
use bollard::plugin::{ContainerSummary, ContainerSummaryStateEnum};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};

use crate::control::db;
use crate::control::docker::{self, Error, Replica, Spec};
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
    /// Changes to the App's env: "v" = set, null = remove; names not listed keep their value.
    /// Often holds secrets: never stored, logged or sent over SSE
    pub env: Option<EnvChanges>,
}

pub type EnvChanges = BTreeMap<String, Option<String>>;

/// Names go to Docker as NAME=value: letter or _, then letters, digits, _
pub fn check_env(env: &Option<EnvChanges>) -> Result<(), String> {
    for k in env.iter().flat_map(|e| e.keys()) {
        let ok = k
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok {
            return Err(format!("bad env name {k:?}"));
        }
    }
    Ok(())
}

/// Running Version's env ("NAME=value") + the request's changes -> env of the new Version, sorted
pub fn merge_env(kept: &[String], changes: &Option<EnvChanges>) -> Vec<String> {
    let mut env: BTreeMap<&str, &str> = kept.iter().filter_map(|kv| kv.split_once('=')).collect();
    for (k, v) in changes.iter().flatten() {
        match v {
            Some(v) => env.insert(k, v),
            None => env.remove(k.as_str()),
        };
    }
    env.into_iter().map(|(k, v)| format!("{k}={v}")).collect()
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

/// One Deployment of one App: what its progress events are tagged with
pub struct Deployment<'a> {
    pub s: &'a AppState,
    pub id: i64,
    pub host: &'a str,
}

impl Deployment<'_> {
    /// Record how the Deployment is going and tell SSE listeners (nobody listening is fine)
    pub fn emit(&self, step: &str, detail: &str) {
        let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let e = db::Event {
            at: &at,
            step,
            detail,
        };
        if let Err(err) = db::add_event(&self.s.db.lock().unwrap(), self.id, &e) {
            eprintln!("  [deploy] record event of #{}: {err}", self.id);
        }
        self.send(step, detail, &at);
    }

    /// Live-only progress inside a step ("3/7 layers · 45/120 MB"): sent over SSE, not recorded
    pub fn progress(&self, detail: &str) {
        let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        self.send("progress", detail, &at);
    }

    fn send(&self, step: &str, detail: &str, at: &str) {
        let msg = serde_json::json!({ "id": self.id, "host": self.host, "step": step, "detail": detail, "at": at });
        let _ = self.s.events.send(msg.to_string());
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
        let d = Deployment {
            s: &s,
            id,
            host: &host,
        };
        let res = run(&d, req).await;
        let err = res.as_ref().err().map(|e| e.to_string());
        if let Err(e) = db::finish(&s.db.lock().unwrap(), id, err.as_deref()) {
            eprintln!("  [deploy] record finish of #{id}: {e}");
        }
        match &err {
            None => d.emit("succeeded", ""),
            Some(e) => d.emit("failed", e),
        }
        res
    });
    Ok(Some((id, handle)))
}

/// What the steps of one Deployment hand to each other
struct Work {
    req: DeployReq,
    health_path: String,
    env: Vec<String>,
    spec: Spec,
    green: Vec<Replica>,
    cut: usize,
}

type StepFuture<'a> = Pin<Box<dyn Future<Output = Result<(), Error>> + Send + 'a>>;

/// One step: `name` goes into the history and SSE, with `detail(work)` as it starts.
/// The step fails the Deployment by returning an error, after cleaning up what it started.
struct Step {
    name: &'static str,
    detail: fn(&Work) -> String,
    run: for<'a> fn(&'a Deployment<'a>, &'a mut Work) -> StepFuture<'a>,
}

/// The steps of every Deployment, in order. `run` announces and times each one.
const PIPELINE: [Step; 4] = [
    Step {
        name: "pulling",
        detail: |w| w.req.image.clone(),
        run: pull,
    },
    Step {
        name: "starting",
        detail: |w| w.spec.digest.clone(),
        run: start_green,
    },
    Step {
        name: "waiting_ready",
        detail: |w| format!("GET {} on {}", w.health_path, urls(&w.green).join(", ")),
        run: wait_green,
    },
    Step {
        name: "draining",
        detail: |_| "traffic is on the new Version".to_string(),
        run: switch_version,
    },
];

/// List blue, work out the env, then [`PIPELINE`], then remove blue
async fn run(d: &Deployment<'_>, req: DeployReq) -> Result<DeployRes, Error> {
    let blue = list_blue(&d.s.docker, d.host).await?;
    check_env(&req.env)?;
    // start from the running Version's env (read back from Docker), apply the request's changes
    let env = merge_env(&kept_env(&d.s.docker, &blue).await?, &req.env);
    let mut w = Work {
        health_path: req.health_path.clone().unwrap_or_else(|| "/".to_string()),
        req,
        env,
        spec: Spec::default(),
        green: Vec::new(),
        cut: 0,
    };
    let mut ms: HashMap<&str, u128> = HashMap::new();
    for step in &PIPELINE {
        d.emit(step.name, &(step.detail)(&w));
        let t = Instant::now();
        (step.run)(d, &mut w).await?;
        ms.insert(step.name, t.elapsed().as_millis());
    }
    remove_all(&d.s.docker, blue.iter().filter_map(|c| c.id.as_deref())).await;
    println!("  [deploy] {}: {ms:?} ms, cut {}", d.host, w.cut);
    Ok(DeployRes {
        digest: w.spec.digest,
        replicas: urls(&w.green).iter().map(|u| u.to_string()).collect(),
        pull_ms: ms["pulling"],
        start_ms: ms["starting"],
        ready_ms: ms["waiting_ready"],
        drain_ms: ms["draining"],
        cut: w.cut,
    })
}

fn urls(green: &[Replica]) -> Vec<&str> {
    green.iter().map(|r| r.url.as_str()).collect()
}

/// Running containers of `host` (blue). Stopped ones belong to an earlier failed Deployment,
/// kept only so their log could be read: removed here.
async fn list_blue(docker: &Docker, host: &str) -> Result<Vec<ContainerSummary>, Error> {
    let (blue, stale): (Vec<_>, Vec<_>) = docker::list(docker, Some(host))
        .await?
        .into_iter()
        .partition(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING));
    remove_all(docker, stale.iter().filter_map(|c| c.id.as_deref())).await;
    Ok(blue)
}

fn pull<'a>(d: &'a Deployment<'a>, w: &'a mut Work) -> StepFuture<'a> {
    Box::pin(async move {
        w.spec = docker::pull(&d.s.docker, &w.req.image, w.req.port, |p| d.progress(p)).await?;
        db::set_digest(&d.s.db.lock().unwrap(), d.id, &w.spec.digest)?;
        Ok(())
    })
}

/// Start the green Replicas; if one fails, stop the ones already started
fn start_green<'a>(d: &'a Deployment<'a>, w: &'a mut Work) -> StepFuture<'a> {
    Box::pin(async move {
        let new = docker::NewReplica {
            deployment: d.id,
            host: d.host,
            health_path: &w.health_path,
            spec: &w.spec,
            env: &w.env,
        };
        for _ in 0..w.req.replicas.unwrap_or(1).max(1) {
            match docker::start_replica(&d.s.docker, &new).await {
                Ok(r) => w.green.push(r),
                Err(e) => {
                    stop_all(&d.s.docker, w.green.iter().map(|r| r.id.as_str())).await;
                    return Err(e);
                }
            }
        }
        Ok(())
    })
}

/// Wait until green is Ready. On failure green is stopped, not removed:
/// its log stays readable until the next deploy of this host removes it.
fn wait_green<'a>(d: &'a Deployment<'a>, w: &'a mut Work) -> StepFuture<'a> {
    Box::pin(async move {
        let ids: Vec<&str> = w.green.iter().map(|r| r.id.as_str()).collect();
        if let Err(e) = wait_ready(&d.s.docker, &ids, &urls(&w.green), &w.health_path).await {
            stop_all(&d.s.docker, ids.iter().copied()).await;
            return Err(e.into());
        }
        Ok(())
    })
}

/// Version switch: swap the Route to green, drain blue (removing blue comes after the pipeline)
fn switch_version<'a>(d: &'a Deployment<'a>, w: &'a mut Work) -> StepFuture<'a> {
    Box::pin(async move {
        // blue's Route as requests see it now: its Replicas carry the In-flight counters
        let old = d.s.router.find_route(d.host);
        d.s.router.set_route(d.host, &w.health_path, urls(&w.green));
        if let Some(old) = old {
            w.cut = drain_blue(&old).await;
        }
        Ok(())
    })
}

/// `MINIPAAS_DRAIN` = bench controls: `none` removes blue right after the swap, `fixed` waits 3 s
async fn drain_blue(old: &Route) -> usize {
    match std::env::var("MINIPAAS_DRAIN").as_deref() {
        Ok("none") => old.in_flight(),
        Ok("fixed") => {
            tokio::time::sleep(Duration::from_secs(3)).await;
            old.in_flight()
        }
        _ => drain(old, Duration::from_secs(30)).await,
    }
}

/// Draining: wait until blue has no in-flight requests, at most `limit`
/// Returns how many were still running at the limit (they are cut and count as Failed requests).
async fn drain(old: &Route, limit: Duration) -> usize {
    let deadline = Instant::now() + limit;
    loop {
        // first: a request that picked blue just before the swap gets time to register
        tokio::time::sleep(Duration::from_millis(50)).await;
        let n = old.in_flight();
        if n == 0 || Instant::now() >= deadline {
            return n;
        }
    }
}

/// Ready = every replica answers `path` with 2xx; checked every 100 ms, give up after 60 s.
/// A container that exits fails it at once (checked every second) instead of waiting out the 60 s.
async fn wait_ready(
    docker: &Docker,
    ids: &[&str],
    urls: &[&str],
    path: &str,
) -> Result<(), String> {
    let exited = async {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            for id in ids {
                if let Ok(Some(code)) = docker::exited(docker, id).await {
                    let short = &id[..id.len().min(12)];
                    return format!(
                        "container {short} exited with code {code} before it was Ready (see its log)"
                    );
                }
            }
        }
    };
    let ready = wait_healthy(urls, path);
    tokio::select! {
        ok = ready => if ok { Ok(()) } else { Err(format!("not Ready within 60s: GET {path} on {urls:?}")) },
        e = exited => Err(e),
    }
}

async fn wait_healthy(urls: &[&str], path: &str) -> bool {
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

/// Rebuild the routing table from the containers we created.
/// Per host: keep the serving Replicas (see [`split_serving`]), start them if stopped, remove everything else.
pub async fn recover(s: &AppState) -> Result<(), Error> {
    let mut by_host: HashMap<String, Vec<ContainerSummary>> = HashMap::new();

    for c in docker::list(&s.docker, None).await? {
        if let Some(host) = label(&c, "minipaas.host") {
            by_host.entry(host).or_default().push(c);
        }
    }

    for (host, mut cs) in by_host {
        cs.sort_by_key(|c| std::cmp::Reverse(c.created));
        let (keep, old) = split_serving(&s.db, &host, cs);
        remove_all(&s.docker, old.iter().filter_map(|c| c.id.as_deref())).await;
        start_stopped(&s.docker, &keep).await;
        route_recovered(s, &host, &keep).await;
    }

    Ok(())
}

/// Split `cs` (newest first) into the serving Replicas and the rest.
/// Serving = the Version of the newest running container. When none runs (the host rebooted
/// and Docker left every container stopped), the containers of the last succeeded Deployment:
/// newer stopped ones belong to failed Deployments.
fn split_serving(
    db: &Mutex<Connection>,
    host: &str,
    cs: Vec<ContainerSummary>,
) -> (Vec<ContainerSummary>, Vec<ContainerSummary>) {
    let running = |c: &ContainerSummary| c.state == Some(ContainerSummaryStateEnum::RUNNING);

    // image_id is the same for every container of one digest
    if let Some(version) = cs.iter().find(|c| running(c)).map(|c| c.image_id.clone()) {
        return cs
            .into_iter()
            .partition(|c| running(c) && c.image_id == version);
    }
    let last_ok = db::current(&db.lock().unwrap(), host)
        .ok()
        .flatten()
        .and_then(|d| d["id"].as_i64())
        .map(|id| id.to_string());
    cs.into_iter()
        .partition(|c| last_ok.is_some() && label(c, docker::DEPLOYMENT) == last_ok)
}

async fn start_stopped(docker: &Docker, cs: &[ContainerSummary]) {
    for c in cs {
        if c.state == Some(ContainerSummaryStateEnum::RUNNING) {
            continue;
        }
        let Some(id) = c.id.as_deref() else { continue };
        if let Err(e) = docker::start(docker, id).await {
            eprintln!("  [recover] start {id}: {e}");
        }
    }
}

/// Route `host` to `keep`, reading their bridge IPs now (a restarted container gets a new one)
async fn route_recovered(s: &AppState, host: &str, keep: &[ContainerSummary]) {
    let mut urls = Vec::new();
    for c in keep {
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
            .set_route(host, &path, urls.iter().map(String::as_str).collect());
    }
}

/// Newest running container of an App's containers
pub fn serving(cs: &[ContainerSummary]) -> Option<&ContainerSummary> {
    cs.iter()
        .filter(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
        .max_by_key(|c| c.created)
}

/// Names of the env vars the user set on this container (its `minipaas.env_keys` label)
pub fn env_keys(c: &ContainerSummary) -> Vec<String> {
    label(c, docker::ENV_KEYS)
        .map(|l| {
            l.split(',')
                .filter(|n| !n.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

/// The running Version's user env as "NAME=value"; values are read from Docker, never stored here
async fn kept_env(d: &Docker, blue: &[ContainerSummary]) -> Result<Vec<String>, Error> {
    match serving(blue) {
        Some(c) if !env_keys(c).is_empty() => {
            docker::user_env(d, c.id.as_deref().unwrap_or_default(), &env_keys(c)).await
        }
        _ => Ok(Vec::new()),
    }
}

pub fn label(c: &ContainerSummary, key: &str) -> Option<String> {
    c.labels.as_ref()?.get(key).cloned()
}

async fn stop_all<'a>(docker: &Docker, ids: impl Iterator<Item = &'a str>) {
    for id in ids {
        if let Err(e) = docker::stop(docker, id).await {
            eprintln!("  [deploy] stop {id}: {e}");
        }
    }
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

    fn state() -> Arc<AppState> {
        Arc::new(AppState {
            router: Arc::new(Router::new()),
            docker: Docker::connect_with_local_defaults().unwrap(),
            deploy_lock: Default::default(),
            events: tokio::sync::broadcast::channel(16).0,
            api_key: String::new(),
            admin_hash: None,
            sessions: Default::default(),
            db: Mutex::new(db::open(":memory:").unwrap()),
        })
    }

    async fn deploy(s: &Arc<AppState>, host: &str) -> (i64, DeployRes) {
        let req = DeployReq {
            image: "traefik/whoami:latest".into(),
            port: None,
            health_path: None,
            replicas: Some(2),
            env: None,
        };
        let (id, handle) = start(s.clone(), host.into(), req).unwrap().unwrap();
        (id, handle.await.unwrap().unwrap())
    }

    #[tokio::test]
    #[ignore = "runs two real deploys of traefik/whoami through Docker"]
    async fn pipeline_runs_every_step_and_replaces_blue() {
        let s = state();
        let host = "pipeline-test.localhost";
        let (_, first) = deploy(&s, host).await;
        let (id, second) = deploy(&s, host).await;

        let steps: Vec<String> = db::events(&s.db.lock().unwrap(), id)
            .unwrap()
            .iter()
            .map(|e| e["step"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(
            steps,
            [
                "pulling",
                "starting",
                "waiting_ready",
                "draining",
                "succeeded"
            ]
        );
        assert_eq!(second.replicas.len(), 2);
        assert_eq!(second.cut, 0);
        assert!(second.ready_ms > 0 && second.start_ms > 0);
        let route = s.router.find_route(host).unwrap();
        assert!(route.next_backend().is_some());

        // blue (the first deploy) is gone; only the second's 2 Replicas run
        let cs = docker::list(&s.docker, Some(host)).await.unwrap();
        assert_eq!(cs.len(), 2);
        assert!(first.replicas.iter().all(|u| !second.replicas.contains(u)));
        remove_all(&s.docker, cs.iter().filter_map(|c| c.id.as_deref())).await;
    }

    #[tokio::test]
    #[ignore = "deploys traefik/whoami through Docker, then stops its containers"]
    async fn recover_restarts_the_last_succeeded_deployment_after_a_reboot() {
        let s = state();
        let host = "recover-test.localhost";
        deploy(&s, host).await;
        let cs = docker::list(&s.docker, Some(host)).await.unwrap();
        let ids: Vec<&str> = cs.iter().filter_map(|c| c.id.as_deref()).collect();
        // what a reboot leaves behind: every container stopped, none removed
        stop_all(&s.docker, ids.iter().copied()).await;

        // a fresh process starts with an empty routing table
        s.router.remove_route(host);
        recover(&s).await.unwrap();

        let cs = docker::list(&s.docker, Some(host)).await.unwrap();
        assert_eq!(cs.len(), 2);
        assert!(
            cs.iter()
                .all(|c| c.state == Some(ContainerSummaryStateEnum::RUNNING))
        );
        assert!(s.router.find_route(host).is_some());
        remove_all(&s.docker, cs.iter().filter_map(|c| c.id.as_deref())).await;
    }

    #[test]
    fn env_changes_merge_onto_the_running_env_and_bad_names_are_refused() {
        let ch = |pairs: &[(&str, Option<&str>)]| -> Option<EnvChanges> {
            Some(
                pairs
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.map(String::from)))
                    .collect(),
            )
        };
        let kept = ["DB=postgres://a=b".to_string(), "LOG=info".to_string()];
        // nothing sent = same env
        assert_eq!(merge_env(&kept, &None), kept);
        // set one, change one (value keeps '='), remove one
        assert_eq!(
            merge_env(
                &kept,
                &ch(&[("LOG", None), ("DB", Some("x=y")), ("NEW", Some(""))])
            ),
            ["DB=x=y", "NEW="]
        );
        // removing a name that is not there is fine
        assert_eq!(merge_env(&[], &ch(&[("GONE", None)])), Vec::<String>::new());

        assert_eq!(
            check_env(&ch(&[("POSTGRES_PASSWORD", Some("v")), ("_X1", None)])),
            Ok(())
        );
        for bad in ["", "1X", "A-B", "A B", "A=B"] {
            assert!(
                check_env(&ch(&[(bad, Some("v"))])).is_err(),
                "{bad:?} must be rejected"
            );
        }
    }
}
