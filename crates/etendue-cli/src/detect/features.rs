//! `features.json`: what `etendue detect` writes, the labels checked against the ground truth,
//! and the per-camera summary.

use serde::{Deserialize, Serialize};

/// A detection within this distance of a ground-truth corner is its match
/// (also the G4.2 matching radius).
pub const MATCH_PX: f64 = 1.5;
/// `features.json` format version.
pub const FEATURES_VERSION: u32 = 1;

/// The index and distance of the point in `points` nearest to `p`.
pub fn nearest(points: impl IntoIterator<Item = [f64; 2]>, p: [f64; 2]) -> Option<(usize, f64)> {
    points
        .into_iter()
        .enumerate()
        .map(|(i, q)| (i, (q[0] - p[0]).hypot(q[1] - p[1])))
        .min_by(|a, b| a.1.total_cmp(&b.1))
}

/// Why a view has no features.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewStatus {
    /// Features found and labelled.
    Ok,
    /// The image was not rendered (e.g. `etendue render --camera` chose others).
    NoImage,
    /// The detector found no board.
    NoBoard,
    /// Too little of the board is seen: a chessboard's labels do not span the
    /// whole board, or a self-identifying target's fragment is too small to
    /// decode.
    Partial,
    /// The board's rotation or position is not decided: a chessboard's square
    /// colours, a marker board's circles that fit two frames, a PuzzleBoard
    /// whose pieces decode to different places.
    Ambiguous,
    /// A grid was found but its markers, circles or code did not identify it.
    Undecoded,
}

/// One detected board point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Feature {
    /// Index into the target's points (`gt.json` `target.points`).
    pub point: usize,
    /// Detected pixel `[u, v]`, in the dataset's pixel-centre convention.
    pub pixel: [f64; 2],
}

/// The labels checked against the analytic ground truth.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    /// Target points with an analytic pixel in this view that face the camera: what the
    /// features are matched against.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub visible: usize,
    /// Features whose nearest analytic pixel is their own point's, within [`MATCH_PX`].
    pub matched: usize,
    /// Features nearer to another point's analytic pixel.
    pub mislabelled: usize,
    /// Features with no analytic pixel within [`MATCH_PX`].
    pub unmatched: usize,
    /// Labelled corners whose label names no point of the target (not
    /// features).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub off_board: usize,
    /// Signed mean horizontal residual `(detected_x - truth_x)` over matched features (accuracy).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub bias_x_px: f64,
    /// Signed mean vertical residual `(detected_y - truth_y)` over matched features (accuracy).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub bias_y_px: f64,
    /// Horizontal residual standard deviation around `bias_x_px` (precision).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub std_x_px: f64,
    /// Vertical residual standard deviation around `bias_y_px` (precision).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub std_y_px: f64,
    /// Combined radial residual standard deviation `hypot(std_x_px, std_y_px)` (precision).
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub std_px: f64,
    /// Median radial residual over matched features.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub median_px: f64,
    /// 95th-percentile radial residual over matched features.
    #[serde(default, skip_serializing_if = "is_zero_f64")]
    pub p95_px: f64,
    /// RMS distance of the matched features to their analytic pixels.
    pub rms_px: f64,
    /// Largest such distance.
    pub max_px: f64,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

fn is_zero_f64(v: &f64) -> bool {
    *v == 0.0
}

/// What the detector found in one image.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureView {
    /// Camera id.
    pub camera: String,
    /// Image path relative to the dataset directory.
    pub image: String,
    /// Outcome.
    pub status: ViewStatus,
    /// Why the view has no features, in the detector's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// Board points found, by point index.
    pub points: Vec<Feature>,
    /// The labels against the ground truth.
    pub check: Check,
}

/// One capture.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatureCapture {
    /// Capture id.
    pub id: String,
    /// One view per camera, in dataset camera order.
    pub views: Vec<FeatureView>,
}

/// `features.json`: detected correspondences of a dataset, laid out like
/// `gt.json`'s captures.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Features {
    /// [`FEATURES_VERSION`].
    pub version: u32,
    /// The target's kind, as a printed target names it (`chessboard`,
    /// `charuco`, `marker_board`, `puzzle_board`, `puzzlepole`); empty in
    /// files written before it was recorded (chessboards).
    #[serde(default)]
    pub kind: String,
    /// The corner detector and the board labeller.
    pub detector: String,
    /// The `[detector]` section calibration-rs's detector ran with (its `DetectorSpec`), for
    /// the targets it detects; absent for calib-targets' detectors and in files written before
    /// it was recorded. A distortion-aware calibration detects again with it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detector_settings: Option<serde_json::Value>,
    /// One entry per capture, in `gt.json` order.
    pub captures: Vec<FeatureCapture>,
}

/// Check labelled features against a view's analytic pixels
/// (`truth[point]`, `None` for points behind the camera or facing away).
pub fn check(points: &[Feature], truth: &[Option<[f64; 2]>]) -> Check {
    let mut out = Check::default();
    let candidates: Vec<(usize, [f64; 2])> = truth
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((i, (*p)?)))
        .collect();
    out.visible = candidates.len();
    let mut residuals: Vec<[f64; 2]> = Vec::new();
    let mut dists: Vec<f64> = Vec::new();
    for f in points {
        match nearest(candidates.iter().map(|c| c.1), f.pixel) {
            Some((k, d)) if d <= MATCH_PX => {
                if candidates[k].0 == f.point {
                    out.matched += 1;
                    residuals.push([
                        f.pixel[0] - candidates[k].1[0],
                        f.pixel[1] - candidates[k].1[1],
                    ]);
                    dists.push(d);
                    out.max_px = out.max_px.max(d);
                } else {
                    out.mislabelled += 1;
                }
            }
            _ => out.unmatched += 1,
        }
    }
    if !residuals.is_empty() {
        let n = residuals.len() as f64;
        let sq: f64 = dists.iter().map(|d| d * d).sum();
        out.rms_px = (sq / n).sqrt();
        out.bias_x_px = residuals.iter().map(|r| r[0]).sum::<f64>() / n;
        out.bias_y_px = residuals.iter().map(|r| r[1]).sum::<f64>() / n;
        let var_x = residuals
            .iter()
            .map(|r| (r[0] - out.bias_x_px).powi(2))
            .sum::<f64>()
            / n;
        let var_y = residuals
            .iter()
            .map(|r| (r[1] - out.bias_y_px).powi(2))
            .sum::<f64>()
            / n;
        out.std_x_px = var_x.sqrt();
        out.std_y_px = var_y.sqrt();
        out.std_px = (var_x + var_y).sqrt();
        dists.sort_by(f64::total_cmp);
        out.median_px = percentile_sorted(&dists, 0.50);
        out.p95_px = percentile_sorted(&dists, 0.95);
    }
    out
}

fn percentile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

fn weighted_quantile(items: &[(f64, usize)], q: f64) -> f64 {
    let mut pairs: Vec<(f64, usize)> = items.iter().copied().filter(|&(_, w)| w > 0).collect();
    if pairs.is_empty() {
        return 0.0;
    }
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let total: usize = pairs.iter().map(|p| p.1).sum();
    let target = q.clamp(0.0, 1.0) * total as f64;
    let mut acc = 0usize;
    for &(val, w) in &pairs {
        acc += w;
        if (acc as f64) >= target {
            return val;
        }
    }
    pairs.last().map(|p| p.0).unwrap_or(0.0)
}

/// Detection results of one camera.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct CameraSummary {
    /// Camera id.
    pub camera: String,
    /// Views with an image.
    pub views: usize,
    /// Views by outcome.
    pub ok: usize,
    /// Views where no board was found.
    pub no_board: usize,
    /// Views where too little of the board was seen.
    pub partial: usize,
    /// Views whose rotation or position was not decided.
    pub ambiguous: usize,
    /// Views whose grid was found but not identified.
    pub undecoded: usize,
    /// Features found.
    pub points: usize,
    /// Target points with an analytic pixel, summed over the imaged views ([`Check::visible`]).
    pub visible: usize,
    /// Detected features matched to ground truth.
    pub matched: usize,
    /// Features nearer another point's analytic pixel.
    pub mislabelled: usize,
    /// Features with no analytic pixel near.
    pub unmatched: usize,
    /// Labelled corners that name no point of the target.
    pub off_board: usize,
    /// Pooled signed mean horizontal residual (accuracy).
    pub bias_x_px: f64,
    /// Pooled signed mean vertical residual (accuracy).
    pub bias_y_px: f64,
    /// Pooled bias magnitude `hypot(bias_x_px, bias_y_px)` (accuracy).
    pub bias_px: f64,
    /// Pooled radial residual standard deviation (precision).
    pub std_px: f64,
    /// Matched-weighted median of per-view median radial errors.
    pub median_px: f64,
    /// Matched-weighted 95th percentile of per-view p95 radial errors.
    pub p95_px: f64,
    /// RMS distance of matched features to their analytic pixels.
    pub rms_px: f64,
    /// Largest such distance.
    pub max_px: f64,
}

impl Features {
    /// Per camera, in dataset order: what was found. Cameras without images
    /// have `views == 0`.
    #[must_use]
    pub fn summary(&self) -> Vec<CameraSummary> {
        let Some(first) = self.captures.first() else {
            return vec![];
        };
        (0..first.views.len())
            .map(|i| {
                let views: Vec<&FeatureView> = self
                    .captures
                    .iter()
                    .filter_map(|c| c.views.get(i))
                    .filter(|v| v.status != ViewStatus::NoImage)
                    .collect();
                let count = |s: ViewStatus| views.iter().filter(|v| v.status == s).count();
                let matched: usize = views.iter().map(|v| v.check.matched).sum();
                let visible: usize = views.iter().map(|v| v.check.visible).sum();
                let denom = matched.max(1) as f64;
                let sq: f64 = views
                    .iter()
                    .map(|v| v.check.rms_px.powi(2) * v.check.matched as f64)
                    .sum();
                let bias_x_px = if matched > 0 {
                    views
                        .iter()
                        .map(|v| v.check.bias_x_px * v.check.matched as f64)
                        .sum::<f64>()
                        / denom
                } else {
                    0.0
                };
                let bias_y_px = if matched > 0 {
                    views
                        .iter()
                        .map(|v| v.check.bias_y_px * v.check.matched as f64)
                        .sum::<f64>()
                        / denom
                } else {
                    0.0
                };
                let std_px = if matched > 0 {
                    let var_x = views
                        .iter()
                        .map(|v| {
                            v.check.matched as f64
                                * (v.check.std_x_px.powi(2)
                                    + (v.check.bias_x_px - bias_x_px).powi(2))
                        })
                        .sum::<f64>()
                        / denom;
                    let var_y = views
                        .iter()
                        .map(|v| {
                            v.check.matched as f64
                                * (v.check.std_y_px.powi(2)
                                    + (v.check.bias_y_px - bias_y_px).powi(2))
                        })
                        .sum::<f64>()
                        / denom;
                    (var_x + var_y).sqrt()
                } else {
                    0.0
                };
                let medians: Vec<(f64, usize)> = views
                    .iter()
                    .map(|v| (v.check.median_px, v.check.matched))
                    .collect();
                let p95s: Vec<(f64, usize)> = views
                    .iter()
                    .map(|v| (v.check.p95_px, v.check.matched))
                    .collect();
                CameraSummary {
                    camera: first.views[i].camera.clone(),
                    views: views.len(),
                    ok: count(ViewStatus::Ok),
                    no_board: count(ViewStatus::NoBoard),
                    partial: count(ViewStatus::Partial),
                    ambiguous: count(ViewStatus::Ambiguous),
                    undecoded: count(ViewStatus::Undecoded),
                    points: views.iter().map(|v| v.points.len()).sum(),
                    visible,
                    matched,
                    mislabelled: views.iter().map(|v| v.check.mislabelled).sum(),
                    unmatched: views.iter().map(|v| v.check.unmatched).sum(),
                    off_board: views.iter().map(|v| v.check.off_board).sum(),
                    bias_x_px,
                    bias_y_px,
                    bias_px: bias_x_px.hypot(bias_y_px),
                    std_px,
                    median_px: weighted_quantile(&medians, 0.50),
                    p95_px: weighted_quantile(&p95s, 0.95),
                    rms_px: (sq / denom).sqrt(),
                    max_px: views.iter().map(|v| v.check.max_px).fold(0.0, f64::max),
                }
            })
            .collect()
    }
}

/// [`Features::summary`] as a Markdown table, plus a warning line if any
/// label disagrees with the ground truth.
#[must_use]
pub fn summary_table(summary: &[CameraSummary]) -> Vec<String> {
    let mut lines = vec![
        "| camera | views ok | no board | partial | ambiguous | undecoded | points | mislabelled | unmatched | off board | RMS vs GT px | max px |".to_owned(),
        "|---|---|---|---|---|---|---|---|---|---|---|---|".to_owned(),
    ];
    for c in summary {
        lines.push(if c.views == 0 {
            format!("| {} | no images |", c.camera)
        } else {
            format!(
                "| {} | {}/{} | {} | {} | {} | {} | {} | {} | {} | {} | {:.4} | {:.4} |",
                c.camera,
                c.ok,
                c.views,
                c.no_board,
                c.partial,
                c.ambiguous,
                c.undecoded,
                c.points,
                c.mislabelled,
                c.unmatched,
                c.off_board,
                c.rms_px,
                c.max_px
            )
        });
    }
    let wrong: usize = summary
        .iter()
        .map(|c| c.mislabelled + c.unmatched + c.off_board)
        .sum();
    if wrong > 0 {
        lines.push(format!(
            "warning: {wrong} label(s) disagree with the ground truth; they are kept as detected"
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_counts_mislabels_and_strays() {
        let truth = vec![Some([10.0, 10.0]), Some([40.0, 10.0]), None];
        let points = [
            Feature {
                point: 0,
                pixel: [10.1, 10.0],
            },
            Feature {
                point: 0,
                pixel: [40.0, 10.2],
            },
            Feature {
                point: 2,
                pixel: [90.0, 90.0],
            },
        ];
        let c = check(&points, &truth);
        assert_eq!(
            (c.visible, c.matched, c.mislabelled, c.unmatched),
            (2, 1, 1, 1)
        );
        assert!((c.rms_px - 0.1).abs() < 1e-9);
        assert!((c.bias_x_px - 0.1).abs() < 1e-9);
        assert!(c.std_px < 1e-9);
    }

    #[test]
    fn check_separates_bias_and_precision_across_views() {
        let truth = vec![Some([10.0, 10.0]), Some([20.0, 10.0])];
        let v1_pts = [
            Feature {
                point: 0,
                pixel: [10.3, 10.0],
            },
            Feature {
                point: 1,
                pixel: [20.1, 10.0],
            },
        ];
        let c1 = check(&v1_pts, &truth);
        assert_eq!(c1.visible, 2);
        assert!((c1.bias_x_px - 0.2).abs() < 1e-9);
        assert!((c1.std_x_px - 0.1).abs() < 1e-9);
        assert!((c1.median_px - 0.2).abs() < 1e-9);
        assert!((c1.p95_px - 0.29).abs() < 1e-9);

        let v2_pts = [
            Feature {
                point: 0,
                pixel: [10.0, 10.0],
            },
            Feature {
                point: 1,
                pixel: [20.0, 10.0],
            },
        ];
        let c2 = check(&v2_pts, &truth);
        let f = Features {
            version: FEATURES_VERSION,
            kind: "ringgrid".into(),
            detector: "test".into(),
            detector_settings: None,
            captures: vec![
                FeatureCapture {
                    id: "c0".into(),
                    views: vec![FeatureView {
                        camera: "cam".into(),
                        image: "c0.png".into(),
                        status: ViewStatus::Ok,
                        reason: None,
                        points: v1_pts.to_vec(),
                        check: c1,
                    }],
                },
                FeatureCapture {
                    id: "c1".into(),
                    views: vec![FeatureView {
                        camera: "cam".into(),
                        image: "c1.png".into(),
                        status: ViewStatus::Ok,
                        reason: None,
                        points: v2_pts.to_vec(),
                        check: c2,
                    }],
                },
            ],
        };
        let s = &f.summary()[0];
        assert_eq!((s.matched, s.visible), (4, 4));
        assert!((s.bias_x_px - 0.1).abs() < 1e-9);
        assert!((s.bias_px - 0.1).abs() < 1e-9);
        // Combined residuals: [+0.3, +0.1, 0.0, 0.0], mean=0.1, diffs=[+0.2, 0.0, -0.1, -0.1], sum sq = 0.06, var = 0.015
        assert!((s.std_px - (0.015_f64).sqrt()).abs() < 1e-9);
    }

    #[test]
    fn old_features_files_still_read() {
        // P5-1b's features.json: no kind, no reason, no off_board.
        let text = r#"{"version": 1, "detector": "d", "captures": [{"id": "c0", "views": [
            {"camera": "a", "image": "i.png", "status": "ok", "points": [{"point": 0, "pixel": [1, 2]}],
             "check": {"matched": 1, "mislabelled": 0, "unmatched": 0, "rms_px": 0.1, "max_px": 0.1}}]}]}"#;
        let f: Features = serde_json::from_str(text).unwrap();
        assert_eq!(f.kind, "");
        assert_eq!(f.summary()[0].ok, 1);
    }
}
