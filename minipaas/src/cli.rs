//! `minipaas <command>`: the control plane API from a terminal or CI. See docs/reference/cli.md.

use bytes::Bytes;
use http_body_util::{BodyExt, Full};
use hyper::{Method, Request};
use hyper_util::client::legacy::{Client, connect::HttpConnector};
use hyper_util::rt::TokioExecutor;
use serde_json::{Value, json};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::time::Duration;

type Error = Box<dyn std::error::Error + Send + Sync>;

const USAGE: &str = "usage:
  minipaas [serve]                        run the router (:3000) and the API (:3001)
  minipaas login [url]                    save the API URL and key (key read from stdin)
  minipaas logout                         forget the saved URL and key
  minipaas apps
  minipaas deploy <host> <image> [--port N] [--health PATH] [--replicas N] [--env-file FILE]
  minipaas logs <host|#id> [--first] [-n LINES]
  minipaas history [host]
  minipaas rollback <host> <#id>
  minipaas delete <host>
  minipaas hash-password                  argon2 hash of stdin, for MINIPAAS_ADMIN_HASH";

/// Runs one command; the exit code is 1 when it failed (a failed deploy included), so CI can use it.
pub async fn main(args: &[String]) -> i32 {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    match run(&args).await {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("minipaas: {e}");
            1
        }
    }
}

async fn run(args: &[&str]) -> Result<(), Error> {
    match args {
        ["login"] => login("http://127.0.0.1:3001").await,
        ["login", url] => login(url).await,
        ["logout"] => logout(),
        ["apps"] => apps(&Api::load()?).await,
        ["deploy", host, image, opts @ ..] => {
            let body = deploy_body(image, opts)?;
            deploy(&Api::load()?, host, body).await
        }
        ["logs", target, opts @ ..] => logs(&Api::load()?, target, opts).await,
        ["history"] => history(&Api::load()?, "").await,
        ["history", host] => history(&Api::load()?, host).await,
        ["rollback", host, id] => rollback(&Api::load()?, host, id).await,
        ["delete", host] => delete(&Api::load()?, host).await,
        _ => Err(USAGE.into()),
    }
}

struct Api {
    url: String,
    key: String,
    http: Client<HttpConnector, Full<Bytes>>,
}

fn config_path() -> String {
    format!(
        "{}/.config/minipaas/credentials",
        std::env::var("HOME").unwrap_or_default()
    )
}

impl Api {
    /// URL and key from MINIPAAS_URL / MINIPAAS_API_KEY, else from the file `login` wrote.
    fn load() -> Result<Self, Error> {
        let saved = std::fs::read_to_string(config_path()).unwrap_or_default();
        let (saved_url, saved_key) = saved.split_once('\n').unwrap_or(("", ""));
        let url = std::env::var("MINIPAAS_URL").unwrap_or(saved_url.to_string());
        let key = std::env::var("MINIPAAS_API_KEY").unwrap_or(saved_key.trim().to_string());
        if key.is_empty() {
            return Err("no API key: run `minipaas login` or set MINIPAAS_API_KEY".into());
        }
        Ok(Self::new(&url, &key))
    }

    fn new(url: &str, key: &str) -> Self {
        let url = if url.is_empty() {
            "http://127.0.0.1:3001"
        } else {
            url
        };
        Api {
            url: url.trim_end_matches('/').to_string(),
            key: key.to_string(),
            http: Client::builder(TokioExecutor::new()).build_http(),
        }
    }

    /// 2xx: the JSON body (Null when empty). Otherwise the status and body text are the error.
    async fn send(&self, method: Method, path: &str, body: Option<Value>) -> Result<Value, Error> {
        let req = Request::builder()
            .method(method)
            .uri(format!("{}{path}", self.url))
            .header("authorization", format!("Bearer {}", self.key))
            .header("content-type", "application/json")
            .body(Full::from(body.map(|b| b.to_string()).unwrap_or_default()))?;
        let res = self.http.request(req).await?;
        let status = res.status();
        let bytes = res.into_body().collect().await?.to_bytes();
        if !status.is_success() {
            return Err(format!("{status} {}", String::from_utf8_lossy(&bytes).trim()).into());
        }
        if bytes.is_empty() {
            return Ok(Value::Null);
        }
        Ok(serde_json::from_slice(&bytes)?)
    }

    async fn get(&self, path: &str) -> Result<Value, Error> {
        self.send(Method::GET, path, None).await
    }
}

async fn login(url: &str) -> Result<(), Error> {
    let key = read_secret("API key: ")?;
    Api::new(url, &key).get("/apps").await?;
    let path = config_path();
    std::fs::create_dir_all(path.trim_end_matches("/credentials"))?;
    let _ = std::fs::remove_file(&path);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)?;
    writeln!(file, "{url}\n{key}")?;
    println!("saved to {path}");
    Ok(())
}

fn logout() -> Result<(), Error> {
    let path = config_path();
    match std::fs::remove_file(&path) {
        Ok(()) => println!("removed {path}"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => println!("not logged in"),
        Err(e) => return Err(e.into()),
    }
    if std::env::var_os("MINIPAAS_API_KEY").is_some() {
        println!("MINIPAAS_API_KEY is still set in this shell and is still used");
    }
    Ok(())
}

/// One line from stdin, not echoed when stdin is a terminal.
fn read_secret(prompt: &str) -> Result<String, Error> {
    use std::io::IsTerminal;
    let tty = std::io::stdin().is_terminal();
    if tty {
        eprint!("{prompt}");
        std::process::Command::new("stty").arg("-echo").status()?;
    }
    let mut line = String::new();
    let read = std::io::stdin().read_line(&mut line);
    if tty {
        std::process::Command::new("stty").arg("echo").status()?;
        eprintln!();
    }
    read?;
    Ok(line.trim().to_string())
}

async fn apps(api: &Api) -> Result<(), Error> {
    for app in api.get("/apps").await?.as_array().into_iter().flatten() {
        let replicas = app["replicas"].as_array().map_or(&[][..], Vec::as_slice);
        let ready = replicas.iter().filter(|r| r["ready"] == true).count();
        println!(
            "{:<28} {ready}/{} ready  {:<40} last: {}",
            text(&app["host"]),
            replicas.len(),
            text(&app["current"]["image"]),
            text(&app["last"]["status"]),
        );
    }
    Ok(())
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("-")
}

fn deploy_body(image: &str, opts: &[&str]) -> Result<Value, Error> {
    let mut body = json!({ "image": image });
    for pair in opts.chunks(2) {
        let [flag, value] = pair else {
            return Err(format!("{} needs a value", pair[0]).into());
        };
        match *flag {
            "--port" => body["port"] = value.parse::<u16>()?.into(),
            "--health" => body["health_path"] = (*value).into(),
            "--replicas" => body["replicas"] = value.parse::<u8>()?.into(),
            "--env-file" => body["env"] = read_env_file(value)?,
            _ => return Err(format!("unknown option {flag}\n{USAGE}").into()),
        }
    }
    Ok(body)
}

/// NAME=value per line; blank lines and # comments skipped. Values are never printed.
fn read_env_file(path: &str) -> Result<Value, Error> {
    let mut env = serde_json::Map::new();
    for (n, line) in std::fs::read_to_string(path)?.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (name, value) = line
            .split_once('=')
            .ok_or(format!("{path} line {}: expected NAME=value", n + 1))?;
        env.insert(name.trim().to_string(), value.into());
    }
    Ok(env.into())
}

/// Start a Deployment, then print its recorded events until it ends.
async fn deploy(api: &Api, host: &str, body: Value) -> Result<(), Error> {
    let started = api
        .send(Method::POST, &format!("/apps/{host}/deploy"), Some(body))
        .await?;
    let id = started["id"]
        .as_i64()
        .ok_or("no deployment id in the answer")?;
    println!("deployment #{id}");
    let mut seen = 0;
    loop {
        let events = api.get(&format!("/deployments/{id}/events")).await?;
        let events = events.as_array().map_or(&[][..], Vec::as_slice);
        for e in &events[seen..] {
            println!("  {:<14} {}", text(&e["step"]), text(&e["detail"]));
        }
        seen = events.len();
        match events.last().map(|e| text(&e["step"])) {
            Some("succeeded") => return Ok(()),
            Some("failed") => {
                return Err(
                    format!("deployment #{id} failed (its log: minipaas logs #{id})").into(),
                );
            }
            _ => tokio::time::sleep(Duration::from_millis(300)).await,
        }
    }
}

async fn logs(api: &Api, target: &str, opts: &[&str]) -> Result<(), Error> {
    let id = match target.strip_prefix('#') {
        Some(id) => id.to_string(),
        None => {
            let app = api.get(&format!("/apps/{target}")).await?;
            app["current"]["id"]
                .as_i64()
                .ok_or("no serving Version")?
                .to_string()
        }
    };
    let lines = opts
        .iter()
        .skip_while(|o| **o != "-n")
        .nth(1)
        .unwrap_or(&"50");
    let from = if opts.contains(&"--first") {
        "start"
    } else {
        "end"
    };
    let path = format!("/deployments/{id}/logs?lines={lines}&from={from}");
    for c in api.get(&path).await?.as_array().into_iter().flatten() {
        println!("== {} ({})", text(&c["container"]), text(&c["status"]));
        for line in c["lines"].as_array().into_iter().flatten() {
            println!("{}", text(line));
        }
    }
    Ok(())
}

async fn history(api: &Api, host: &str) -> Result<(), Error> {
    let path = if host.is_empty() {
        "/deployments".to_string()
    } else {
        format!("/deployments?host={host}")
    };
    for d in api.get(&path).await?.as_array().into_iter().flatten() {
        println!(
            "#{:<4} {:<10} {:<24} {:<40} {} {}",
            d["id"],
            text(&d["status"]),
            text(&d["host"]),
            text(&d["image"]),
            text(&d["started_at"]),
            d["error"].as_str().unwrap_or(""),
        );
    }
    Ok(())
}

/// Deploy the digest an earlier Deployment ran, with the App's current port, health path and size.
async fn rollback(api: &Api, host: &str, id: &str) -> Result<(), Error> {
    let old = api
        .get(&format!("/deployments/{}", id.trim_start_matches('#')))
        .await?;
    if old["host"] != host {
        return Err(format!("deployment {id} is not of {host}").into());
    }
    let digest = old["digest"]
        .as_str()
        .ok_or("that deployment has no digest (its pull failed)")?;
    let app = api.get(&format!("/apps/{host}")).await?;
    let body = json!({
        "image": digest,
        "port": app["port"],
        "health_path": app["health_path"],
        "replicas": app["replicas"].as_array().map_or(1, Vec::len),
    });
    deploy(api, host, body).await
}

async fn delete(api: &Api, host: &str) -> Result<(), Error> {
    api.send(Method::DELETE, &format!("/apps/{host}"), None)
        .await?;
    println!("removed {host}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deploy_flags_become_the_request_body() {
        let env = std::env::temp_dir().join("minipaas-cli-test.env");
        std::fs::write(&env, "# comment\n\nA=1\nB = x=y\n").unwrap();
        let opts = [
            "--port",
            "8080",
            "--replicas",
            "2",
            "--env-file",
            env.to_str().unwrap(),
        ];
        assert_eq!(
            deploy_body("img:v1", &opts).unwrap(),
            json!({"image": "img:v1", "port": 8080, "replicas": 2, "env": {"A": "1", "B": " x=y"}})
        );
        assert!(deploy_body("img", &["--port"]).is_err());
        assert!(deploy_body("img", &["--nope", "1"]).is_err());
    }
}
