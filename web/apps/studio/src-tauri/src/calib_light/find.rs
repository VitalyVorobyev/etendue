//! Finding `calib-light-server` as Blender is found (ADR 0014): the path set in the studio, else
//! `$ETENDUE_CALIB_LIGHT`, else `calib-light-server` on `PATH`, else cargo's install folder (an
//! app started from the Finder or a desktop menu does not see a shell's `PATH`). Its version is
//! what `--version` prints.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::range::{Version, parse_version};

/// The executable's file name.
#[cfg(windows)]
pub(crate) const EXE: &str = "calib-light-server.exe";
#[cfg(not(windows))]
pub(crate) const EXE: &str = "calib-light-server";

/// Where to look, in order: `setting`, `$ETENDUE_CALIB_LIGHT`, each folder of `path` (a `PATH`
/// value), then `<home>/.cargo/bin`.
pub(crate) fn candidates(
    setting: Option<&Path>,
    env: Option<PathBuf>,
    path: Option<&std::ffi::OsStr>,
    home: Option<PathBuf>,
) -> Vec<PathBuf> {
    if let Some(p) = setting.filter(|p| !p.as_os_str().is_empty()) {
        return vec![p.to_owned()];
    }
    if let Some(p) = env.filter(|p| !p.as_os_str().is_empty()) {
        return vec![p];
    }
    let mut out: Vec<PathBuf> = path
        .map(|p| std::env::split_paths(p).map(|d| d.join(EXE)).collect())
        .unwrap_or_default();
    if let Some(home) = home {
        out.push(home.join(".cargo").join("bin").join(EXE));
    }
    out
}

/// The candidates of this process's environment.
pub(crate) fn candidates_here(setting: Option<&Path>) -> Vec<PathBuf> {
    let home =
        std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    candidates(
        setting,
        std::env::var_os("ETENDUE_CALIB_LIGHT").map(PathBuf::from),
        std::env::var_os("PATH").as_deref(),
        home,
    )
}

/// A command for `exe` that opens no console window on Windows.
pub(crate) fn command(exe: &Path) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// The version `exe --version` prints.
///
/// # Errors
///
/// If it does not run, or prints no version.
pub(crate) fn version(exe: &Path) -> Result<(Version, String), String> {
    let out = command(exe)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("running {}: {e}", exe.display()))?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    parse_version(&text)
        .map(|v| (v, text.clone()))
        .ok_or_else(|| {
            format!(
                "`{} --version` printed no version ({text:?})",
                exe.display()
            )
        })
}

/// The first candidate that is a file, with its version; else the candidates tried and why the
/// last failed.
pub(crate) fn find(candidates: &[PathBuf]) -> Result<(PathBuf, Version), (Vec<PathBuf>, String)> {
    let mut why = format!("{EXE} was not found");
    for exe in candidates {
        if !exe.is_file() {
            continue;
        }
        match version(exe) {
            Ok((v, _)) => return Ok((exe.clone(), v)),
            Err(e) => why = e,
        }
    }
    Err((candidates.to_vec(), why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_setting_wins_then_the_environment_then_path_and_cargo() {
        let set = Path::new("/opt/cl/calib-light-server");
        assert_eq!(
            candidates(Some(set), Some("/env/cl".into()), None, None),
            vec![set.to_owned()]
        );
        assert_eq!(
            candidates(Some(Path::new("")), Some("/env/cl".into()), None, None),
            vec![PathBuf::from("/env/cl")]
        );
        let path = std::env::join_paths(["/a", "/b"]).unwrap();
        let found = candidates(None, None, Some(&path), Some("/home/u".into()));
        assert_eq!(
            found,
            vec![
                Path::new("/a").join(EXE),
                Path::new("/b").join(EXE),
                Path::new("/home/u/.cargo/bin").join(EXE),
            ]
        );
    }

    #[test]
    fn nothing_found_lists_what_was_tried() {
        let tried = vec![PathBuf::from("/nope/calib-light-server")];
        let (listed, why) = find(&tried).unwrap_err();
        assert_eq!(listed, tried);
        assert!(why.contains("not found"), "{why}");
    }
}
