//! The calib-light-server versions the studio speaks to (ADR 0014): a range stated in
//! `etendue.toml`'s `[calib_light] version`, read as the Blender pin is (the nearest file above
//! the data root that states one), and the version a server reports.
//!
//! A range is comparators joined by commas, all of which must hold: `>=0.3.1, <0.4`. A bare
//! version is a series, as the Blender pin reads: `0.3` takes every 0.3.x, `0.3.1` only that one.
//! Missing parts count as 0 in a comparison (`<0.4` is `<0.4.0`); a pre-release or build suffix
//! is ignored.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// A version, `major.minor.patch`.
pub(crate) type Version = [u64; 3];

/// One comparator of a [`Range`].
#[derive(Clone, Debug, PartialEq)]
enum Bound {
    /// `op` against a version.
    Compare(Ordering, bool, Version),
    /// A series: the first `n` parts equal.
    Series(Version, usize),
}

/// A version range, as `etendue.toml` states it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Range {
    text: String,
    bounds: Vec<Bound>,
}

/// The parts of `text` (`0.3`, `0.3.1`, `0.3.1-dev`), and how many were given.
fn parts(text: &str) -> Option<(Version, usize)> {
    let core = text.trim().split(['-', '+']).next()?;
    let mut out = [0u64; 3];
    let mut n = 0;
    for part in core.split('.') {
        if n == 3 {
            return None;
        }
        out[n] = part.parse().ok()?;
        n += 1;
    }
    (n > 0).then_some((out, n))
}

/// `version` as a server reports it (`0.3.1`, or `calib-light-server 0.3.1` from `--version`).
pub(crate) fn parse_version(text: &str) -> Option<Version> {
    let word = text.split_whitespace().last()?;
    parts(word).map(|(v, _)| v)
}

/// `v` as `x.y.z`.
pub(crate) fn show(v: Version) -> String {
    format!("{}.{}.{}", v[0], v[1], v[2])
}

impl Range {
    /// The range `text` states.
    ///
    /// # Errors
    ///
    /// A comparator that does not read.
    pub(crate) fn parse(text: &str) -> Result<Self, String> {
        let bad = || format!("`{text}` is not a version range (say `>=0.3.1, <0.4`)");
        let mut bounds = Vec::new();
        for item in text.split(',') {
            let item = item.trim();
            let (op, rest) = [">=", "<=", ">", "<", "="]
                .iter()
                .find_map(|op| item.strip_prefix(op).map(|rest| (*op, rest)))
                .unwrap_or(("", item));
            let (v, n) = parts(rest).ok_or_else(bad)?;
            bounds.push(match op {
                ">=" => Bound::Compare(Ordering::Greater, true, v),
                ">" => Bound::Compare(Ordering::Greater, false, v),
                "<=" => Bound::Compare(Ordering::Less, true, v),
                "<" => Bound::Compare(Ordering::Less, false, v),
                "=" => Bound::Compare(Ordering::Equal, true, v),
                _ => Bound::Series(v, n),
            });
        }
        Ok(Self {
            text: text.trim().to_owned(),
            bounds,
        })
    }

    /// Whether `v` is in the range.
    pub(crate) fn contains(&self, v: Version) -> bool {
        self.bounds.iter().all(|b| match b {
            Bound::Compare(want, or_equal, w) => {
                let got = v.cmp(w);
                got == *want || (*or_equal && got == Ordering::Equal)
            }
            Bound::Series(w, n) => v[..*n] == w[..*n],
        })
    }

    /// The range as written.
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

/// The `[calib_light] version` range of the nearest `etendue.toml` above `start` that states one,
/// and its file; `None` when none does.
///
/// # Errors
///
/// A file that does not parse, or a range that does not read.
pub(crate) fn pinned(start: &Path) -> Result<Option<(Range, PathBuf)>, String> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let file = d.join("etendue.toml");
        if file.is_file() {
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let doc: toml::Table = text
                .parse()
                .map_err(|e| format!("{}: {e}", file.display()))?;
            if let Some(v) = doc
                .get("calib_light")
                .and_then(|t| t.get("version"))
                .and_then(|v| v.as_str())
            {
                let range = Range::parse(v).map_err(|e| format!("{}: {e}", file.display()))?;
                return Ok(Some((range, file)));
            }
        }
        dir = d.parent();
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_range_holds_every_comparator() {
        let r = Range::parse(">=0.3.1, <0.4").unwrap();
        assert!(!r.contains([0, 3, 0]));
        assert!(r.contains([0, 3, 1]));
        assert!(r.contains([0, 3, 9]));
        assert!(!r.contains([0, 4, 0]));
        assert!(!r.contains([1, 0, 0]));
        let r = Range::parse(">0.2.9,<=0.3.0").unwrap();
        assert!(r.contains([0, 3, 0]));
        assert!(!r.contains([0, 2, 9]));
        assert!(Range::parse("=0.3.1").unwrap().contains([0, 3, 1]));
        assert!(!Range::parse("=0.3.1").unwrap().contains([0, 3, 2]));
    }

    #[test]
    fn a_bare_version_is_a_series_as_the_blender_pin() {
        let series = Range::parse("0.3").unwrap();
        assert!(series.contains([0, 3, 0]) && series.contains([0, 3, 7]));
        assert!(!series.contains([0, 4, 0]));
        let exact = Range::parse("0.3.1").unwrap();
        assert!(exact.contains([0, 3, 1]) && !exact.contains([0, 3, 2]));
    }

    #[test]
    fn what_does_not_read_is_refused() {
        for bad in ["", ">=", "0.x", "1.2.3.4", ">=0.3,", "~0.3"] {
            assert!(Range::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn versions_read_from_a_server() {
        assert_eq!(parse_version("calib-light-server 0.3.1"), Some([0, 3, 1]));
        assert_eq!(parse_version("0.4.0-dev\n"), Some([0, 4, 0]));
        assert_eq!(parse_version("0.4"), Some([0, 4, 0]));
        assert_eq!(parse_version("calib-light-server"), None);
        assert_eq!(show([0, 3, 1]), "0.3.1");
    }

    #[test]
    fn the_checkout_pins_a_range() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
        let (range, file) = pinned(&root).unwrap().expect("etendue.toml states a range");
        assert!(file.ends_with("etendue.toml"));
        assert!(range.contains([0, 3, 1]), "{}", range.text());
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("etendue.toml"),
            "[blender]\nversion = \"5.2\"\n",
        )
        .unwrap();
        // A file without the pin does not end the search; none above a temporary folder states one.
        let nested = dir.path().join("a");
        std::fs::create_dir(&nested).unwrap();
        assert!(
            pinned(&nested)
                .unwrap()
                .is_none_or(|(_, f)| f != dir.path().join("etendue.toml"))
        );
        std::fs::write(
            dir.path().join("etendue.toml"),
            "[calib_light]\nversion = \"~1\"\n",
        )
        .unwrap();
        assert!(pinned(&nested).is_err());
    }
}
