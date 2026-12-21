use bollard::Docker;
use bollard::models::CreateImageInfo;
use bollard::models::{ContainerCreateBody, ContainerInspectResponse};
use bollard::plugin::{ContainerSummary, HostConfig};
use bollard::query_parameters::{
    CreateContainerOptions, CreateImageOptionsBuilder, InspectContainerOptions,
    ListContainersOptionsBuilder, LogsOptionsBuilder, RemoveContainerOptionsBuilder,
    StartContainerOptions, StopContainerOptionsBuilder,
};
use futures_util::TryStreamExt;
use std::collections::HashMap;

pub type Error = Box<dyn std::error::Error + Send + Sync>;

/// One started Replica
pub struct Replica {
    pub id: String,
    pub url: String,
}

/// What a deploy asks for, after defaults are filled in
#[derive(Default)]
pub struct Spec {
    pub digest: String,
    pub port: u16,
}

/// Label on every Replica: id of the Deployment that started it
pub const DEPLOYMENT: &str = "minipaas.deployment";

/// Label on every Replica: names of the env vars the user set (values live only in Docker)
pub const ENV_KEYS: &str = "minipaas.env_keys";

/// Layers and bytes of one pull, from Docker's progress messages
#[derive(Default)]
pub struct PullProgress {
    /// layer id -> (bytes done, bytes total, finished)
    layers: HashMap<String, (i64, i64, bool)>,
}

impl PullProgress {
    pub fn update(&mut self, info: &CreateImageInfo) {
        let (Some(id), Some(status)) = (&info.id, &info.status) else {
            return;
        };
        // messages without a layer ("Pulling from library/x", "Digest: ...") have a tag or repo as id
        let layer = matches!(
            status.as_str(),
            "Pulling fs layer"
                | "Waiting"
                | "Downloading"
                | "Verifying Checksum"
                | "Download complete"
                | "Extracting"
                | "Pull complete"
                | "Already exists"
        );
        if !layer {
            return;
        }
        let e = self.layers.entry(id.clone()).or_default();
        if let Some(d) = &info.progress_detail
            && status == "Downloading"
        {
            e.0 = d.current.unwrap_or(e.0);
            e.1 = d.total.unwrap_or(e.1);
        }
        if status == "Download complete" {
            e.0 = e.1;
        }
        if status == "Pull complete" || status == "Already exists" {
            e.2 = true;
        }
    }

    /// "3/7 layers · 45.2/120.0 MB"
    pub fn text(&self) -> String {
        let done = self.layers.values().filter(|l| l.2).count();
        let (cur, total) = self
            .layers
            .values()
            .fold((0, 0), |a, l| (a.0 + l.0, a.1 + l.1));
        let mb = |b: i64| b as f64 / 1_000_000.0;
        format!(
            "{done}/{} layers · {:.1}/{:.1} MB",
            self.layers.len(),
            mb(cur),
            mb(total)
        )
    }
}

/// Pull `image` again and read its digest and port (`port` given, or the single `EXPOSE`).
/// `progress` gets a "x/y layers · MB" line at most once a second.
pub async fn pull(
    docker: &Docker,
    image: &str,
    port: Option<u16>,
    mut progress: impl FnMut(&str) + Send,
) -> Result<Spec, Error> {
    let image = &with_tag(image);
    let opts = CreateImageOptionsBuilder::default()
        .from_image(image)
        .build();
    let pull = async {
        let mut stream = docker.create_image(Some(opts), None, None);
        let mut p = PullProgress::default();
        let mut last = std::time::Instant::now();
        while let Some(info) = stream.try_next().await? {
            p.update(&info);
            if last.elapsed() >= std::time::Duration::from_secs(1) && !p.layers.is_empty() {
                progress(&p.text());
                last = std::time::Instant::now();
            }
        }
        Ok::<_, Error>(())
    };
    // a stuck registry would otherwise hold the global deploy lock forever
    tokio::time::timeout(std::time::Duration::from_secs(300), pull)
        .await
        .map_err(|_| "pull timed out after 300 s")??;

    let img = docker.inspect_image(image).await?;
    let digests = img.repo_digests.unwrap_or_default();
    let prefix = format!("{}@", repo_of(image));
    let digest = digests
        .iter()
        .find(|d| d.starts_with(&prefix))
        .or(digests.first())
        .cloned()
        .ok_or("image has no digest (built locally? push it to a registry)")?;
    let port = match port {
        Some(p) => p,
        None => {
            let exposed = img.config.and_then(|c| c.exposed_ports).unwrap_or_default();
            match exposed.as_slice() {
                // "8080/tcp" -> 8080
                [one] => one.split('/').next().unwrap_or("").parse()?,
                [] => return Err("no port given and image has no EXPOSE".into()),
                _ => {
                    return Err(format!("image exposes several ports {exposed:?}, give one").into());
                }
            }
        }
    };
    Ok(Spec { digest, port })
}

/// "postgres" -> "postgres:latest". Without a tag the Engine API pulls *every* tag of the repo.
fn with_tag(image: &str) -> String {
    if image.contains('@') || repo_of(image) != image {
        image.to_string()
    } else {
        format!("{image}:latest")
    }
}

/// "localhost:5000/app:v1" -> "localhost:5000/app" (keeps a registry port, drops tag or digest)
fn repo_of(image: &str) -> &str {
    let image = image.split('@').next().unwrap_or(image);
    match image.rsplit_once(':') {
        Some((repo, tag)) if !tag.contains('/') => repo,
        _ => image,
    }
}

/// Everything one new Replica is created from
pub struct NewReplica<'a> {
    pub deployment: i64,
    pub host: &'a str,
    pub health_path: &'a str,
    pub spec: &'a Spec,
    pub env: &'a [String],
}

/// Start one container on the default bridge network
pub async fn start_replica(docker: &Docker, r: &NewReplica<'_>) -> Result<Replica, Error> {
    let id = docker
        .create_container(None::<CreateContainerOptions>, container_body(r))
        .await?
        .id;
    start(docker, &id).await?;

    let info = docker
        .inspect_container(&id, None::<InspectContainerOptions>)
        .await?;
    match replica_url(&info, r.spec.port) {
        Some(url) => Ok(Replica { id, url }),
        None => {
            remove(docker, &id).await.ok();
            Err("container has no IP on bridge".into())
        }
    }
}

fn container_body(r: &NewReplica) -> ContainerCreateBody {
    ContainerCreateBody {
        image: Some(r.spec.digest.clone()),
        env: (!r.env.is_empty()).then(|| r.env.to_vec()),
        // labels are the source of truth for running Replicas (ADR 0003)
        labels: Some(HashMap::from([
            ("minipaas.host".to_string(), r.host.to_string()),
            ("minipaas.port".to_string(), r.spec.port.to_string()),
            (
                "minipaas.health_path".to_string(),
                r.health_path.to_string(),
            ),
            (ENV_KEYS.to_string(), env_names(r.env).join(",")),
            // which Deployment made it: its log can be fetched from the Deployment page
            (DEPLOYMENT.to_string(), r.deployment.to_string()),
        ])),
        // bench: same CPUs as the other systems app gets (e.g. "4-7") unset = no limit
        host_config: Some(HostConfig {
            cpuset_cpus: std::env::var("MINIPAAS_REPLICA_CPUS")
                .ok()
                .filter(|s| !s.is_empty()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// Where the router sends traffic for this container (ADR 0002).
// Linux + bridge only. Docker Desktop (Mac/Win) or remote host -> publish port and return host:port here
fn replica_url(info: &ContainerInspectResponse, port: u16) -> Option<String> {
    let ip = info
        .network_settings
        .as_ref()?
        .networks
        .as_ref()?
        .get("bridge")?
        .ip_address
        .as_ref()?;
    (!ip.is_empty()).then(|| format!("http://{ip}:{port}"))
}

/// ["A=1", "B=x=y"] -> ["A", "B"]
pub fn env_names(env: &[String]) -> Vec<&str> {
    env.iter()
        .map(|kv| kv.split('=').next().unwrap_or(kv))
        .collect()
}

/// The env vars named in the container's `minipaas.env_keys` label, as "NAME=value"
/// (the rest of its env comes from the image: PATH, ...)
pub async fn user_env(docker: &Docker, id: &str, names: &[String]) -> Result<Vec<String>, Error> {
    let info = docker
        .inspect_container(id, None::<InspectContainerOptions>)
        .await?;
    let env = info.config.and_then(|c| c.env).unwrap_or_default();
    Ok(env
        .into_iter()
        .filter(|kv| {
            names
                .iter()
                .any(|n| kv.split('=').next() == Some(n.as_str()))
        })
        .collect())
}

/// Start a created or stopped container
pub async fn start(docker: &Docker, id: &str) -> Result<(), Error> {
    Ok(docker
        .start_container(id, None::<StartContainerOptions>)
        .await?)
}

/// Stop a container but keep it, so its log can still be read (failed Deployments)
pub async fn stop(docker: &Docker, id: &str) -> Result<(), Error> {
    let opts = StopContainerOptionsBuilder::default().t(2).build();
    Ok(docker.stop_container(id, Some(opts)).await?)
}

/// Exit code if the container is no longer running, None while it runs
pub async fn exited(docker: &Docker, id: &str) -> Result<Option<i64>, Error> {
    let info = docker
        .inspect_container(id, None::<InspectContainerOptions>)
        .await?;
    let st = info.state.unwrap_or_default();
    Ok((!st.running.unwrap_or(false)).then(|| st.exit_code.unwrap_or(-1)))
}

/// `n` lines of a container's stdout + stderr with timestamps: the last ones, or the first ones
pub async fn logs(
    docker: &Docker,
    id: &str,
    n: usize,
    from_end: bool,
) -> Result<Vec<String>, Error> {
    let opts = LogsOptionsBuilder::default()
        .stdout(true)
        .stderr(true)
        .timestamps(true)
        .tail(&if from_end {
            n.to_string()
        } else {
            "all".to_string()
        })
        .build();
    let mut stream = docker.logs(id, Some(opts));
    let mut out = Vec::new();
    // from the start: stop reading once there are enough lines
    while let Some(chunk) = stream.try_next().await? {
        out.extend(
            String::from_utf8_lossy(&chunk.into_bytes())
                .lines()
                .map(String::from),
        );
        if !from_end && out.len() >= n {
            break;
        }
    }
    Ok(pick(out, n, from_end))
}

/// First or last `n` lines
fn pick(mut lines: Vec<String>, n: usize, from_end: bool) -> Vec<String> {
    if from_end {
        lines.split_off(lines.len().saturating_sub(n))
    } else {
        lines.truncate(n);
        lines
    }
}

/// Containers started by one Deployment (label `minipaas.deployment`), stopped ones included
pub async fn of_deployment(docker: &Docker, id: i64) -> Result<Vec<ContainerSummary>, Error> {
    let filters = HashMap::from([("label".to_string(), vec![format!("{DEPLOYMENT}={id}")])]);
    let opts = ListContainersOptionsBuilder::default()
        .all(true)
        .filters(&filters)
        .build();
    Ok(docker.list_containers(Some(opts)).await?)
}

/// Stop and delete a container
pub async fn remove(docker: &Docker, id: &str) -> Result<(), Error> {
    let opts = RemoveContainerOptionsBuilder::default().force(true).build();
    Ok(docker.remove_container(id, Some(opts)).await?)
}

/// Containers we created (found by label); `host` = only that App's. Includes stopped ones.
pub async fn list(docker: &Docker, host: Option<&str>) -> Result<Vec<ContainerSummary>, Error> {
    let label = match host {
        Some(h) => format!("minipaas.host={h}"),
        None => "minipaas.host".to_string(),
    };
    let filters = HashMap::from([("label".to_string(), vec![label])]);
    let opts = ListContainersOptionsBuilder::default()
        .all(true)
        .filters(&filters)
        .build();
    Ok(docker.list_containers(Some(opts)).await?)
}

/// Router address of an existing contrainer (used when rebuilding Routes on start)
pub async fn url_of(docker: &Docker, id: &str, port: u16) -> Option<String> {
    let info = docker
        .inspect_container(id, None::<InspectContainerOptions>)
        .await
        .ok()?;
    replica_url(&info, port)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs Docker and network: cargo test -- --ignored
    #[tokio::test]
    #[ignore = "test try pull image -> start replica -> check health -> remove contrainer"]
    async fn pulls_starts_and_reaches_container_by_ip() {
        let docker = Docker::connect_with_local_defaults().unwrap();
        let spec = pull(&docker, "traefik/whoami:latest", None, |_| {})
            .await
            .unwrap();
        assert!(spec.digest.contains("@sha256:"));
        assert_eq!(spec.port, 80); // from EXPOSE

        let new = NewReplica {
            deployment: 0,
            host: "t.localhost",
            health_path: "/",
            spec: &spec,
            env: &[],
        };
        let r = start_replica(&docker, &new).await.unwrap();
        let b = crate::router::Backend::new(&r.url);
        let mut ready = false;
        for _ in 0..50 {
            if crate::health::check_backend(&b.host, b.port, "/").await {
                ready = true;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        remove(&docker, &r.id).await.unwrap();
        assert!(ready, "{} never answered", r.url);
    }

    #[test]
    fn repo_of_drops_tag_and_digest_but_keeps_registry_port() {
        assert_eq!(
            repo_of("localhost:5000/testapp:v1"),
            "localhost:5000/testapp"
        );
        assert_eq!(repo_of("localhost:5000/testapp"), "localhost:5000/testapp");
        assert_eq!(repo_of("traefik/whoami@sha256:abc"), "traefik/whoami");
        assert_eq!(repo_of("nginx"), "nginx");
    }

    #[test]
    fn pull_progress_counts_layers_and_bytes() {
        let msg = |id: &str, status: &str, cur: Option<i64>, total: Option<i64>| CreateImageInfo {
            id: Some(id.into()),
            status: Some(status.into()),
            progress_detail: Some(bollard::models::ProgressDetail {
                current: cur,
                total,
            }),
            ..Default::default()
        };
        let mut p = PullProgress::default();
        p.update(&msg("latest", "Pulling from library/postgres", None, None)); // not a layer
        p.update(&msg("a", "Already exists", None, None));
        p.update(&msg("b", "Pulling fs layer", None, None));
        p.update(&msg("c", "Waiting", None, None));
        p.update(&msg("b", "Downloading", Some(500_000), Some(2_000_000)));
        assert_eq!(p.text(), "1/3 layers · 0.5/2.0 MB");
        p.update(&msg("b", "Download complete", None, None));
        p.update(&msg("b", "Pull complete", None, None));
        assert_eq!(p.text(), "2/3 layers · 2.0/2.0 MB");
        assert_eq!(env_names(&["A=1".into(), "B=x=y".into()]), ["A", "B"]);
        let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(pick(l(&["1", "2", "3"]), 2, true), l(&["2", "3"]));
        assert_eq!(pick(l(&["1", "2", "3"]), 2, false), l(&["1", "2"]));
        assert_eq!(pick(l(&["1"]), 5, true), l(&["1"]));
    }

    #[test]
    fn with_tag_adds_latest_only_when_no_tag_or_digest() {
        assert_eq!(with_tag("postgres"), "postgres:latest");
        assert_eq!(with_tag("localhost:5000/app"), "localhost:5000/app:latest");
        assert_eq!(with_tag("postgres:17"), "postgres:17");
        assert_eq!(with_tag("localhost:5000/app:v1"), "localhost:5000/app:v1");
        assert_eq!(
            with_tag("traefik/whoami@sha256:abc"),
            "traefik/whoami@sha256:abc"
        );
    }
}
