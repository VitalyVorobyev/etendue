//! The `calib-light-server` process the shell started (ADR 0014): on a free loopback port it
//! chose, its output kept for a failure's message, stopped when asked, when the app exits and
//! when dropped. Nothing else is ever stopped: the shell holds only the child it spawned.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{Arc, Mutex};

use super::find;
use super::range::Version;

/// Lines of the server's output kept.
const TAIL: usize = 40;

/// A free port on the loopback interface (the OS's choice; free when asked).
///
/// # Errors
///
/// If no port can be bound.
pub(crate) fn free_port() -> std::io::Result<u16> {
    Ok(TcpListener::bind(("127.0.0.1", 0))?.local_addr()?.port())
}

/// The server's address on `port`.
pub(crate) fn url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// The started server.
pub(crate) struct Child {
    child: std::process::Child,
    pub(crate) exe: PathBuf,
    pub(crate) version: Version,
    pub(crate) url: String,
    /// It answered its health check.
    pub(crate) ready: bool,
    /// It serves calib-light's pages (`/`), not only the API.
    pub(crate) pages: bool,
    output: Arc<Mutex<VecDeque<String>>>,
}

/// Keep the last [`TAIL`] lines of `from`.
fn drain(from: impl Read + Send + 'static, into: Arc<Mutex<VecDeque<String>>>) {
    std::thread::spawn(move || {
        for line in BufReader::new(from).lines().map_while(Result::ok) {
            let mut tail = into.lock().expect("output lock");
            if tail.len() == TAIL {
                tail.pop_front();
            }
            tail.push_back(line);
        }
    });
}

/// Start `exe` (of `version`) on a free loopback port, serving `static_dir` as its pages if
/// given (else its embedded ones, if it was built with them).
///
/// # Errors
///
/// If no port is free or the process does not start.
pub(crate) fn spawn(
    exe: &Path,
    version: Version,
    static_dir: Option<&Path>,
) -> Result<Child, String> {
    let port = free_port().map_err(|e| format!("no free loopback port: {e}"))?;
    let mut cmd = find::command(exe);
    cmd.args(["--host", "127.0.0.1", "--port", &port.to_string()]);
    if let Some(dir) = static_dir {
        cmd.arg("--static-dir").arg(dir);
    }
    if std::env::var_os("RUST_LOG").is_none() {
        cmd.env("RUST_LOG", "warn");
    }
    let mut child = cmd
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("starting {}: {e}", exe.display()))?;
    let output = Arc::new(Mutex::new(VecDeque::new()));
    if let Some(out) = child.stdout.take() {
        drain(out, output.clone());
    }
    if let Some(err) = child.stderr.take() {
        drain(err, output.clone());
    }
    Ok(Child {
        child,
        exe: exe.to_owned(),
        version,
        url: url(port),
        ready: false,
        pages: false,
        output,
    })
}

impl Child {
    /// The last lines it printed.
    pub(crate) fn tail(&self) -> String {
        let tail = self.output.lock().expect("output lock");
        tail.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    /// Why it is no longer running, if it is not.
    pub(crate) fn exited(&mut self) -> Option<String> {
        let status = self.child.try_wait().ok()??;
        let tail = self.tail();
        Some(if tail.is_empty() {
            format!("calib-light-server exited ({status})")
        } else {
            format!("calib-light-server exited ({status}):\n{tail}")
        })
    }

    /// Stop it and wait for it.
    pub(crate) fn stop(&mut self) {
        if self.child.try_wait().ok().flatten().is_none() {
            let _ = self.child.kill();
        }
        let _ = self.child.wait();
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_free_port_is_on_the_loopback() {
        let port = free_port().unwrap();
        assert!(port > 0);
        assert_eq!(url(port), format!("http://127.0.0.1:{port}"));
    }

    #[test]
    #[cfg(unix)]
    fn a_child_that_exits_says_why_and_stopping_is_safe_twice() {
        // `sh` stands in for the server: it prints and exits on its own.
        let mut cmd = std::process::Command::new("sh");
        cmd.args(["-c", "echo listening; echo oops >&2; exit 3"]);
        let mut child = cmd
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let output = Arc::new(Mutex::new(VecDeque::new()));
        drain(child.stdout.take().unwrap(), output.clone());
        drain(child.stderr.take().unwrap(), output.clone());
        let mut c = Child {
            child,
            exe: "sh".into(),
            version: [0, 0, 0],
            url: url(1),
            ready: false,
            pages: false,
            output,
        };
        let why = (0..200)
            .find_map(|_| {
                std::thread::sleep(std::time::Duration::from_millis(10));
                c.exited()
                    .filter(|w| w.contains("oops") && w.contains("listening"))
            })
            .expect("the child exits");
        assert!(why.contains("exit"), "{why}");
        c.stop();
        c.stop();
    }

    #[test]
    #[cfg(unix)]
    fn stopping_kills_a_running_child() {
        let mut cmd = std::process::Command::new("sleep");
        cmd.arg("30");
        let child = cmd.spawn().unwrap();
        let mut c = Child {
            child,
            exe: "sleep".into(),
            version: [0, 0, 0],
            url: url(1),
            ready: false,
            pages: false,
            output: Arc::default(),
        };
        assert!(c.exited().is_none());
        let started = std::time::Instant::now();
        c.stop();
        assert!(started.elapsed().as_secs() < 5);
        assert!(c.child.try_wait().unwrap().is_some());
    }
}
