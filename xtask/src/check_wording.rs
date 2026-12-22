//! `cargo xtask check-wording`: what users read names no phase, gate or decision record.
//!
//! `P29`, `G24.4` and `ADR 0014` are how the project tracks itself (`docs/`), and mean nothing to
//! someone using the studio, the CLI or the book. Comments and developer docs keep them. Read here:
//! - the book and `README.md`, whole;
//! - the schemas and the examples' JSON, whole (a schema's texts are the Rust types' doc comments);
//! - the studio's and the book demos' code outside comments and tests;
//! - the CLI's code outside comments, and the doc comments clap prints as help.
//!
//! One exception: a calibration report's `gate` field holds the id `"G5.1"` or `"G5.3"`, so a
//! quoted one is the file format's, not prose.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};

/// The commands that measure the project's own gates (`etendue measure …`): for its developers.
const MEASURES: [&str; 2] = [
    "crates/etendue-cli/src/measure.rs",
    "crates/etendue-cli/src/corners.rs",
];

/// How a file is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Text {
    /// Every line.
    Whole,
    /// Lines of code, without comments.
    Code,
    /// Lines of code and `///` comments: clap prints them.
    CodeAndHelp,
}

fn text_of(path: &str) -> Option<Text> {
    let ends = |e: &[&str]| e.iter().any(|e| path.ends_with(e));
    if path == "README.md" || (path.starts_with("book/src/") && ends(&[".md"])) {
        return Some(Text::Whole);
    }
    if (path.starts_with("schemas/") || path.starts_with("examples/")) && ends(&[".json", ".md"]) {
        return Some(Text::Whole);
    }
    if path.starts_with("web/apps/") && path.contains("/src/") && ends(&[".ts", ".tsx"]) {
        return (!path.contains(".test.")).then_some(Text::Code);
    }
    if path.starts_with("crates/etendue-cli/src/") && ends(&[".rs"]) {
        if MEASURES.contains(&path) || path.contains("tests") {
            return None;
        }
        let help = path.ends_with("/main.rs") || path.contains("_cmd");
        return Some(if help { Text::CodeAndHelp } else { Text::Code });
    }
    None
}

/// The first development id in `line`.
fn dev_id(line: &str) -> Option<&str> {
    let b = line.as_bytes();
    let word = |i: usize| {
        b.get(i)
            .is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_')
    };
    let digits = |i: usize| b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
    for i in (0..b.len()).filter(|&i| i == 0 || !word(i - 1)) {
        let end = match b[i] {
            // `P29`, `P20c`; not the percentiles P90 to P99.
            b'P' if digits(i + 1) == 2 && b[i + 1] != b'9' => {
                let e = i + 3;
                if b.get(e).is_some_and(u8::is_ascii_lowercase) {
                    e + 1
                } else {
                    e
                }
            }
            // `G24.4`.
            b'G' if digits(i + 1) > 0 => {
                let dot = i + 1 + digits(i + 1);
                if b.get(dot) != Some(&b'.') || digits(dot + 1) == 0 {
                    continue;
                }
                let e = dot + 1 + digits(dot + 1);
                let id = &line[i..e];
                let quoted = i > 0 && b[i - 1] == b'"' && matches!(b.get(e), Some(b'"' | b'\\'));
                if quoted && ["G5.1", "G5.3"].contains(&id) {
                    continue;
                }
                e
            }
            // `ADR 0014`, `ADR-0014`.
            b'A' if b[i..].starts_with(b"ADR") && b.len() > i + 4 && digits(i + 4) == 4 => i + 8,
            _ => continue,
        };
        if !word(end) {
            return Some(&line[i..end]);
        }
    }
    None
}

/// `line` as `text` reads it: empty for a comment that is not read.
fn read(line: &str, text: Text) -> &str {
    if text == Text::Whole {
        return line;
    }
    let t = line.trim_start();
    if t.starts_with("///") {
        return if text == Text::CodeAndHelp { t } else { "" };
    }
    if ["//", "/*", "*", "{/*"].iter().any(|c| t.starts_with(c)) {
        return "";
    }
    // A trailing comment; `://` is a URL's.
    t.find(" // ").map_or(t, |i| &t[..i])
}

pub fn run(root: &Path) -> Result<()> {
    let out = Command::new("git")
        .args(["ls-files", "--cached", "--others", "--exclude-standard"])
        .current_dir(root)
        .output()
        .context("running git ls-files")?;
    ensure!(out.status.success(), "git ls-files failed");
    let mut files = 0;
    let mut found = Vec::new();
    for path in String::from_utf8(out.stdout)?.lines() {
        let Some(text) = text_of(path) else { continue };
        let Ok(content) = std::fs::read_to_string(root.join(path)) else {
            continue; // Deleted, not committed yet.
        };
        files += 1;
        for (n, line) in content.lines().enumerate() {
            if let Some(id) = dev_id(read(line, text)) {
                found.push(format!("{path}:{}: `{id}`", n + 1));
            }
        }
    }
    ensure!(
        found.is_empty(),
        "development ids in what users read: say what it means instead\n{}",
        found.join("\n")
    );
    println!("wording: {files} files, no phase, gate or decision record named");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_found_and_look_alikes_are_not() {
        for (line, id) in [
            ("a white cell (P28): the", "P28"),
            ("P20c's model", "P20c"),
            ("closure (G24.4)", "G24.4"),
            ("optics (ADR 0008).", "ADR 0008"),
            ("the check (G5.1; G5.3", "G5.1"),
        ] {
            assert_eq!(dev_id(line), Some(id), "{line}");
        }
        for line in [
            "Apple M4 Pro",
            "the P95 error",
            "\"gate\": \"G5.1\"",
            "RGB1.5",
            "P1",
            "FP29",
        ] {
            assert_eq!(dev_id(line), None, "{line}");
        }
    }

    #[test]
    fn comments_are_the_developers_except_help() {
        assert_eq!(read("  /// Fit (P25b)", Text::Code), "");
        assert_eq!(
            read("  /// Fit (P25b)", Text::CodeAndHelp),
            "/// Fit (P25b)"
        );
        assert_eq!(read(" * see ADR 0014", Text::Code), "");
        assert_eq!(read("let a = 1; // G4.2", Text::Code), "let a = 1;");
    }
}
