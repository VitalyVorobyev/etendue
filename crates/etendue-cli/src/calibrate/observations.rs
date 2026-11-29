//! The observations a calibration takes: a detector's (`etendue detect`'s files), checked
//! against the ground truth, and their views as calibration-rs's correspondences.

use anyhow::{Context, Result, ensure};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::observe::{
    ObservationNoise, Observations, ObservedCapture, ObservedPoint, ObservedView,
};
use nalgebra::Isometry3;
use vision_calibration_core::{CorrespondenceView, Pt2, Pt3};

/// Observations from `etendue detect`: `features.json`, and `laser_features.json` for a laser
/// dataset. The robot poses are the ground truth's (exact, as the script reads them).
///
/// # Errors
///
/// When the files do not match the ground truth's captures and cameras.
pub fn from_features(
    gt: &GroundTruth,
    features: &crate::detect::Features,
    laser: Option<&crate::detect::laser::LaserFeatures>,
) -> Result<Observations> {
    ensure!(
        features.version == 1,
        "unsupported features.json version {}",
        features.version
    );
    ensure!(
        features.captures.len() == gt.captures.len()
            && features.captures.iter().zip(&gt.captures).all(|(f, g)| {
                f.id == g.id
                    && f.views
                        .iter()
                        .map(|v| &v.camera)
                        .eq(g.views.iter().map(|v| &v.camera))
            }),
        "features.json does not match gt.json's captures and cameras"
    );
    if let Some(l) = laser {
        ensure!(
            l.version == 1,
            "unsupported laser_features.json version {}",
            l.version
        );
        ensure!(
            l.captures
                .iter()
                .map(|c| &c.id)
                .eq(gt.captures.iter().map(|c| &c.id)),
            "laser_features.json does not match gt.json's captures"
        );
    }
    let captures = features
        .captures
        .iter()
        .zip(&gt.captures)
        .enumerate()
        .map(|(k, (f, g))| ObservedCapture {
            id: f.id.clone(),
            base_se3_tcp: g.base_se3_tcp,
            views: f
                .views
                .iter()
                .map(|v| {
                    let ok = v.status == crate::detect::ViewStatus::Ok;
                    let points = if ok {
                        v.points
                            .iter()
                            .map(|p| {
                                let b = &gt.target.points[p.point];
                                ObservedPoint {
                                    point: p.point,
                                    target_xyz: b.xyz_m.unwrap_or([
                                        b.position_m[0],
                                        b.position_m[1],
                                        0.0,
                                    ]),
                                    pixel: p.pixel,
                                    outlier: false,
                                }
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let stripe = laser
                        .and_then(|l| l.captures[k].views.iter().find(|s| s.camera == v.camera))
                        .map(|s| s.pixels.clone())
                        .unwrap_or_default();
                    ObservedView {
                        camera: v.camera.clone(),
                        points: if points.len() >= 4 {
                            points
                        } else {
                            Vec::new()
                        },
                        laser: if stripe.len() >= 2 {
                            stripe
                        } else {
                            Vec::new()
                        },
                    }
                })
                .collect(),
        })
        .collect();
    Ok(Observations {
        noise: ObservationNoise::default(),
        captures,
    })
}

/// A view's correspondences, if they can fix a homography: at least four points, and on a planar
/// target four of them with no three on a line. The robot hiding most of a board can leave a few
/// points in a row (P22a), from which calibration-rs's initialisation finds no camera.
pub(super) fn correspondences(view: &ObservedView) -> Option<CorrespondenceView> {
    let xyz: Vec<[f64; 3]> = view.points.iter().map(|p| p.target_xyz).collect();
    if xyz.len() < 4 || (xyz.iter().all(|p| p[2] == 0.0) && !four_in_general_position(&xyz)) {
        return None;
    }
    let p3 = view
        .points
        .iter()
        .map(|p| Pt3::new(p.target_xyz[0], p.target_xyz[1], p.target_xyz[2]));
    let p2 = view.points.iter().map(|p| Pt2::new(p.pixel[0], p.pixel[1]));
    CorrespondenceView::new(p3.collect(), p2.collect()).ok()
}

/// How far (m) a point must be from the line through two others to count as off it.
const OFF_LINE_M: f64 = 1e-6;

/// Whether four of `points` (in a plane `z = 0`) have no three on a line: the farthest point from
/// the first, the farthest from the line through those two, then a point off all three lines.
fn four_in_general_position(points: &[[f64; 3]]) -> bool {
    let d = |a: &[f64; 3], b: &[f64; 3]| (a[0] - b[0]).hypot(a[1] - b[1]);
    // Distance of `p` from the line through `a` and `b`.
    let off = |p: &[f64; 3], a: &[f64; 3], b: &[f64; 3]| {
        ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])).abs() / d(a, b)
    };
    let farthest = |score: &dyn Fn(&[f64; 3]) -> f64| {
        points
            .iter()
            .map(|p| (score(p), p))
            .fold((f64::NEG_INFINITY, &points[0]), |m, x| {
                if x.0 > m.0 { x } else { m }
            })
    };
    let a = &points[0];
    let (ab, b) = farthest(&|p| d(p, a));
    if ab <= OFF_LINE_M {
        return false;
    }
    let (abc, c) = farthest(&|p| off(p, a, b));
    if abc <= OFF_LINE_M {
        return false;
    }
    let (fourth, _) = farthest(&|p| off(p, a, b).min(off(p, a, c)).min(off(p, b, c)));
    fourth > OFF_LINE_M
}

pub(super) fn laser_pixels(view: &ObservedView) -> Option<Vec<[f64; 2]>> {
    (view.laser.len() >= 2).then(|| view.laser.clone())
}

/// The captures a workflow's views come from, in order: those `used` admits.
pub(super) fn used_views(
    obs: &Observations,
    used: impl Fn(&ObservedCapture) -> bool,
) -> Vec<usize> {
    (0..obs.captures.len())
        .filter(|&k| used(&obs.captures[k]))
        .collect()
}

/// The views of camera `i`, as planar correspondences.
pub(super) fn planar_views(obs: &Observations, i: usize) -> (Vec<CorrespondenceView>, usize) {
    let views: Vec<CorrespondenceView> = obs
        .captures
        .iter()
        .filter_map(|c| correspondences(&c.views[i]))
        .collect();
    let points = views.iter().map(CorrespondenceView::len).sum();
    (views, points)
}

/// Checks that hold whatever the procedure: the observations are the truth's.
pub(crate) fn check_observations(gt: &GroundTruth, obs: &Observations) -> Result<()> {
    ensure!(
        obs.captures.len() == gt.captures.len()
            && obs.captures.iter().zip(&gt.captures).all(|(o, g)| {
                o.id == g.id
                    && o.views
                        .iter()
                        .map(|v| &v.camera)
                        .eq(g.views.iter().map(|v| &v.camera))
            }),
        "the observations do not match the ground truth's captures and cameras"
    );
    Ok(())
}

/// The robot poses of the captures (a hand-eye stage needs them).
pub(crate) fn robot_poses(obs: &Observations) -> Result<Vec<Isometry3<f64>>> {
    obs.captures
        .iter()
        .map(|c| c.base_se3_tcp.context("a capture has no robot pose"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::four_in_general_position;

    #[test]
    fn four_points_in_general_position_fix_a_homography() {
        let grid =
            |v: &[[f64; 2]]| -> Vec<[f64; 3]> { v.iter().map(|p| [p[0], p[1], 0.0]).collect() };
        // Three on a column and one beside: a degenerate homography.
        assert!(!four_in_general_position(&grid(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [0.0, 2.0]
        ])));
        assert!(!four_in_general_position(&grid(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [2.0, 0.0],
            [3.0, 0.0]
        ])));
        assert!(four_in_general_position(&grid(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [1.0, 1.0]
        ])));
        assert!(four_in_general_position(&grid(&[
            [0.0, 0.0],
            [1.0, 0.0],
            [0.0, 1.0],
            [0.0, 2.0],
            [1.0, 2.0]
        ])));
    }
}
