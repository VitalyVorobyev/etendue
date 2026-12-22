//! Blender itself: finding it, checking its version against the `etendue.toml` pin, and running
//! it on a render job with the embedded script.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, anyhow, bail};
use etendue_synth::job::RenderJob;
use serde::Serialize;

use crate::progress::{Cancelled, Control, Stage};

/// The embedded Blender scripts (`blender/etendue_blender/`), written next to the job: the entry
/// point first.
const SCRIPTS: [(&str, &str); 7] = [
    (
        "render.py",
        include_str!("../../blender/etendue_blender/render.py"),
    ),
    (
        "convert.py",
        include_str!("../../blender/etendue_blender/convert.py"),
    ),
    (
        "materials.py",
        include_str!("../../blender/etendue_blender/materials.py"),
    ),
    (
        "emitters.py",
        include_str!("../../blender/etendue_blender/emitters.py"),
    ),
    (
        "shapes.py",
        include_str!("../../blender/etendue_blender/shapes.py"),
    ),
    (
        "gather.py",
        include_str!("../../blender/etendue_blender/gather.py"),
    ),
    (
        "wallmap.py",
        include_str!("../../blender/etendue_blender/wallmap.py"),
    ),
];

/// A Blender to render with.
#[derive(Clone, Debug, Serialize)]
pub struct Blender {
    /// The executable.
    pub exe: PathBuf,
    /// Its version, from `--version`.
    pub version: String,
    /// The `etendue.toml` pin and the file it is in, if one was found.
    pub pin: Option<(String, PathBuf)>,
}

impl Blender {
    /// Find Blender (`arg`, then `$ETENDUE_BLENDER`, then the platform
    /// default), read its version, and look for a pin in the nearest
    /// `etendue.toml` above each of `search`, in order.
    ///
    /// # Errors
    ///
    /// If Blender does not run or report a version, or an `etendue.toml`
    /// does not parse.
    pub fn find(arg: Option<&Path>, search: &[&Path]) -> Result<Self> {
        let exe = blender_path(arg);
        let version = blender_version(&exe)?;
        Ok(Self {
            exe,
            version,
            pin: pinned_version(search)?,
        })
    }

    /// [`Self::find`], then [`Self::check`]: Blender ready to render, with
    /// any warning passed to `warn`.
    ///
    /// # Errors
    ///
    /// As [`Self::find`] and [`Self::check`].
    pub fn checked(
        arg: Option<&Path>,
        allow_other: bool,
        search: &[&Path],
        mut warn: impl FnMut(String),
    ) -> Result<Self> {
        let blender = Self::find(arg, search)?;
        if let Some(warning) = blender.check(allow_other)? {
            warn(warning);
        }
        Ok(blender)
    }

    /// Whether this Blender may render: `Ok(None)` if it matches its pin,
    /// `Ok(Some(warning))` if there is no pin or `allow_other` lets a
    /// mismatch through. A pin `X.Y` matches every `X.Y.Z` (a release
    /// series); a pin `X.Y.Z` matches that version only.
    ///
    /// # Errors
    ///
    /// If the version differs from the pin and `allow_other` is off.
    pub fn check(&self, allow_other: bool) -> Result<Option<String>> {
        let version = &self.version;
        match &self.pin {
            Some((pin, file)) if !matches_pin(version, pin) && !allow_other => bail!(
                "Blender {version} at {} but {} pins {pin}; install it, point --blender at it, \
                 or pass --allow-blender-version",
                self.exe.display(),
                file.display()
            ),
            Some((pin, _)) if !matches_pin(version, pin) => Ok(Some(format!(
                "warning: rendering with Blender {version}, pinned {pin}"
            ))),
            None => Ok(Some("warning: no etendue.toml Blender pin found".into())),
            _ => Ok(None),
        }
    }
}

/// Whether `version` is `pin`, or a release of the series `pin` (`5.2.1`
/// matches `5.2`, not `5.20`).
fn matches_pin(version: &str, pin: &str) -> bool {
    version == pin
        || version
            .strip_prefix(pin)
            .is_some_and(|rest| rest.starts_with('.'))
}

/// The Blender executable: `arg`, then `$ETENDUE_BLENDER`, then the
/// platform default.
#[must_use]
pub fn blender_path(arg: Option<&Path>) -> PathBuf {
    if let Some(p) = arg {
        return p.to_owned();
    }
    if let Some(p) = std::env::var_os("ETENDUE_BLENDER") {
        return PathBuf::from(p);
    }
    if cfg!(target_os = "macos") {
        PathBuf::from("/Applications/Blender.app/Contents/MacOS/Blender")
    } else {
        PathBuf::from("blender")
    }
}

/// The pinned Blender version from the nearest `etendue.toml` with a
/// `[blender] version` above each of `search`, in order.
fn pinned_version(search: &[&Path]) -> Result<Option<(String, PathBuf)>> {
    for &start in search {
        let mut dir = Some(start);
        while let Some(d) = dir {
            let file = d.join("etendue.toml");
            if file.is_file() {
                let text = std::fs::read_to_string(&file)?;
                let doc: toml::Table = text
                    .parse()
                    .with_context(|| format!("parsing {}", file.display()))?;
                let version = doc
                    .get("blender")
                    .and_then(|b| b.get("version"))
                    .and_then(|v| v.as_str())
                    .map(str::to_owned);
                // A file without a pin (other tool settings) does not end the search.
                if let Some(v) = version {
                    return Ok(Some((v, file)));
                }
            }
            dir = d.parent();
        }
    }
    Ok(None)
}

/// Write `job` to `out`'s `job.json`, and give its path.
pub(super) fn write_job(job: &RenderJob, out: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(out)?;
    let path = out.join("job.json");
    std::fs::write(&path, serde_json::to_string_pretty(job)? + "\n")?;
    Ok(path)
}

/// The version of `exe`, asked once per process while the file is the same: starting Blender takes
/// longer than some renders made from a kept one.
fn blender_version(exe: &Path) -> Result<String> {
    static ASKED: Mutex<Vec<(PathBuf, SystemTime, String)>> = Mutex::new(Vec::new());
    // A bare name is looked up in the path each time.
    let modified = std::fs::metadata(exe).and_then(|m| m.modified()).ok();
    let known = |list: &[(PathBuf, SystemTime, String)]| {
        list.iter()
            .find(|(e, t, _)| e == exe && Some(*t) == modified)
            .map(|(_, _, version)| version.clone())
    };
    if let Some(version) = ASKED.lock().ok().and_then(|list| known(&list)) {
        return Ok(version);
    }
    let version = ask_version(exe)?;
    if let (Some(modified), Ok(mut list)) = (modified, ASKED.lock()) {
        list.retain(|(e, _, _)| e != exe);
        list.push((exe.to_owned(), modified, version.clone()));
    }
    Ok(version)
}

/// `Blender X.Y.Z` from `blender --version`.
fn ask_version(exe: &Path) -> Result<String> {
    let out = Command::new(exe)
        .arg("--version")
        .output()
        .with_context(|| {
            format!(
                "running {} (set --blender or $ETENDUE_BLENDER)",
                exe.display()
            )
        })?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.lines()
        .find_map(|l| l.strip_prefix("Blender "))
        .and_then(|v| v.split_whitespace().next())
        .map(str::to_owned)
        .ok_or_else(|| {
            anyhow!(
                "could not read the Blender version from `{} --version`",
                exe.display()
            )
        })
}
/// Write `job` and the embedded script into `out`, and run Blender on them.
/// Blender's output goes to `ctl` as log lines, and every image it finishes
/// as a [`Stage::Render`] step. Cancelling stops Blender.
///
/// # Errors
///
/// If Blender does not start or fails, a file cannot be written, or the run
/// is cancelled ([`Cancelled`]).
pub fn run_blender(exe: &Path, job: &RenderJob, out: &Path, ctl: &Control) -> Result<()> {
    let job_path = write_job(job, out)?;
    let scripts = out.join(".etendue_blender");
    std::fs::create_dir_all(&scripts)?;
    for (name, text) in SCRIPTS {
        std::fs::write(scripts.join(name), text)?;
    }
    let mut child = Command::new(exe)
        .args([
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(scripts.join("render.py"))
        .arg("--")
        .arg(&job_path)
        .arg(out)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .with_context(|| format!("running {}", exe.display()))?;
    // Both streams, line by line. Lines need not be UTF-8 (paths, locales):
    // a reader that stopped at one would close the pipe and make Blender's
    // next print fail.
    let (tx, rx) = mpsc::channel::<(bool, String)>();
    let forward = |stream: Box<dyn std::io::Read + Send>, is_err: bool| {
        let tx = tx.clone();
        std::thread::spawn(move || {
            let mut stream = BufReader::new(stream);
            let mut buf = Vec::new();
            while matches!(stream.read_until(b'\n', &mut buf), Ok(n) if n > 0) {
                let line = String::from_utf8_lossy(&buf).trim_end().to_owned();
                buf.clear();
                if tx.send((is_err, line)).is_err() {
                    break;
                }
            }
        })
    };
    let readers = [
        forward(
            Box::new(child.stdout.take().expect("stdout is piped")),
            false,
        ),
        forward(
            Box::new(child.stderr.take().expect("stderr is piped")),
            true,
        ),
    ];
    drop(tx);
    // The end of stderr, for the error if Blender fails.
    let mut stderr_tail = std::collections::VecDeque::with_capacity(STDERR_TAIL);
    let total: usize = job.shots.iter().map(|s| s.outputs.len()).sum();
    let mut done = 0;
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((is_err, line)) => {
                if is_err {
                    if stderr_tail.len() == STDERR_TAIL {
                        stderr_tail.pop_front();
                    }
                    stderr_tail.push_back(line.clone());
                }
                // The script's marker, one per image (render.py).
                if line.starts_with("etendue: rendered ") {
                    done += 1;
                    ctl.step(Stage::Render, done, total);
                }
                ctl.log(line);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        if ctl.cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            for r in readers {
                let _ = r.join();
            }
            return Err(Cancelled.into());
        }
    }
    for r in readers {
        let _ = r.join();
    }
    let status = child.wait()?;
    if !status.success() {
        let tail: Vec<String> = stderr_tail.into_iter().collect();
        if tail.is_empty() {
            bail!("Blender failed ({status})");
        }
        bail!("Blender failed ({status}):\n{}", tail.join("\n"));
    }
    Ok(())
}

/// Lines of Blender's stderr kept for the error of a failed run.
const STDERR_TAIL: usize = 20;
#[cfg(test)]
mod tests {
    use super::*;

    fn blender(version: &str, pin: Option<&str>) -> Blender {
        Blender {
            exe: PathBuf::from("blender"),
            version: version.into(),
            pin: pin.map(|p| (p.into(), PathBuf::from("etendue.toml"))),
        }
    }

    #[test]
    fn a_series_pin_takes_its_patch_releases() {
        assert_eq!(blender("5.2.2", Some("5.2")).check(false).unwrap(), None);
        assert_eq!(blender("5.2.0", Some("5.2")).check(false).unwrap(), None);
        assert_eq!(blender("5.2", Some("5.2")).check(false).unwrap(), None);
        assert!(blender("5.20.1", Some("5.2")).check(false).is_err());
        assert!(blender("5.1.1", Some("5.2")).check(false).is_err());
    }

    #[test]
    fn a_full_pin_is_exact() {
        assert_eq!(blender("5.2.2", Some("5.2.2")).check(false).unwrap(), None);
        assert!(blender("5.2.1", Some("5.2.2")).check(false).is_err());
        assert!(
            blender("5.2.1", Some("5.2.2"))
                .check(true)
                .unwrap()
                .is_some()
        );
        assert!(blender("5.2.1", None).check(false).unwrap().is_some());
    }
}
