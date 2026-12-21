//! The shell's side of calib-light's HTTP API (ADR 0014), on tauri's own HTTP client: the health
//! check a started server must answer, whether it serves its pages, and the cell score.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::{Server, Status};

/// How long a started server has to answer its health check.
const START_TIMEOUT: Duration = Duration::from_secs(20);

/// How long a score may take (the server predicts every view of every capture).
const SCORE_TIMEOUT: Duration = Duration::from_secs(300);

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|e| e.to_string())
}

/// The version `/api/health` reports, once the server answers.
async fn health(client: &reqwest::Client, url: &str) -> Option<String> {
    let response = client.get(format!("{url}/api/health")).send().await.ok()?;
    if !response.status().is_success() {
        return None;
    }
    let body: Value = response.json().await.ok()?;
    body["version"].as_str().map(str::to_owned)
}

/// Whether the server serves calib-light's pages at `/` (built with them, or given a folder).
async fn serves_pages(client: &reqwest::Client, url: &str) -> bool {
    let Ok(response) = client.get(format!("{url}/")).send().await else {
        return false;
    };
    let html = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"));
    response.status().is_success() && html
}

/// Wait without blocking the async runtime.
async fn pause(d: Duration) {
    let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(d)).await;
}

/// Wait for the server `server` holds (`exe`, at `url`) to answer, and mark it ready; stopped and
/// failed if it exits or does not answer in time.
pub(crate) async fn wait_ready(
    server: &Server,
    exe: PathBuf,
    url: String,
    range: Option<String>,
) -> Status {
    let gone = |exe: PathBuf| Status::Failed {
        exe,
        message: "stopped while starting".into(),
    };
    let client = match client(Duration::from_secs(2)) {
        Ok(c) => c,
        Err(message) => return Status::Failed { exe, message },
    };
    let started = Instant::now();
    loop {
        if let Some(version) = health(&client, &url).await {
            let pages = serves_pages(&client, &url).await;
            let mut guard = server.0.lock().expect("server lock");
            let Some(child) = guard.as_mut() else {
                return gone(exe);
            };
            child.ready = true;
            child.pages = pages;
            return Status::Running {
                exe,
                version,
                range,
                url,
                pages,
            };
        }
        {
            let mut guard = server.0.lock().expect("server lock");
            let Some(child) = guard.as_mut() else {
                return gone(exe);
            };
            if let Some(message) = child.exited() {
                *guard = None;
                return Status::Failed { exe, message };
            }
            if started.elapsed() > START_TIMEOUT {
                let tail = child.tail();
                if let Some(mut c) = guard.take() {
                    c.stop();
                }
                let secs = START_TIMEOUT.as_secs();
                return Status::Failed {
                    exe,
                    message: format!("no answer from {url} within {secs} s\n{tail}"),
                };
            }
        }
        pause(Duration::from_millis(150)).await;
    }
}

/// `POST {url}/api/cell/score` with `body`: the answer as the server gives it, or why not.
pub(crate) async fn post_score(url: &str, body: &Value) -> Result<Value, String> {
    let response = client(SCORE_TIMEOUT)?
        .post(format!("{url}/api/cell/score"))
        .json(body)
        .send()
        .await
        .map_err(|e| format!("calib-light at {url}: {e}"))?;
    let status = response.status();
    let answer: Value = response
        .json()
        .await
        .map_err(|e| format!("calib-light's answer ({status}) is not JSON: {e}"))?;
    if status.is_success() {
        Ok(answer)
    } else {
        Err(format!(
            "calib-light refused the cell ({status}): {}",
            answer["error"].as_str().unwrap_or("no reason given")
        ))
    }
}
