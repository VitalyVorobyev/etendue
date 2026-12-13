//! A replay's blur measurements against its own truth (gate G25.5): the features its detector
//! found (the replay run's detection cache, filled whether or not the replay's calibration then
//! succeeded), with the board posed where the replay drew it (`gt.json`). Nothing depends on the
//! replay's calibration, so a replay whose calibration fails is compared as well as one whose
//! calibration succeeds.
//!
//! A feature's residual is its detection error, `|detected − true pixel|²`, not a calibration
//! residual: what the replay knows that the real run does not.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use etendue_synth::dataset::GroundTruth;
use etendue_synth::twin::TwinCamera;
use nalgebra::Isometry3;
use vision_calibration_core::CameraModel;
use vision_calibration_dataset::DatasetSpec;

use super::features::{RunFeatures, collect};
use super::sight::Sight;
use crate::calibrate::{CALIBRATION_RS, RUN_CONFIG, RunConfig};
use crate::load::read_json;
use crate::real::replay::{replay_patch, replay_target};
use crate::real::{detector_spec, twin};

/// The replay's dataset folder, its manifest, its ground truth and its run, in its output folder.
const DATASET: &str = "dataset";
const MANIFEST: &str = "dataset.toml";
const GT: &str = "gt.json";
const RUN: &str = "run";

/// Board positions agree with the ground truth's to this (m).
const SAME_POINT_M: f64 = 1e-9;

/// The blur measurements of the replay `etendue real replay` wrote to `out`, a replay of the real
/// run kept in `real_run` (whose configuration the replay detected with). The views' robot poses
/// are the ones the replay rendered at; there are no corrections and no geometry check.
///
/// # Errors
///
/// A replay folder without its ground truth, manifest or detections; a real run that does not
/// read; ground truth whose board or cameras are not the manifest's; or no feature with a blur.
pub fn replay_features(out: &Path, real_run: &Path) -> Result<RunFeatures> {
    let gt: GroundTruth = read_json(&out.join(GT), "replay ground truth")?;
    let data = out.join(DATASET);
    let manifest_path = data.join(MANIFEST);
    let manifest = DatasetSpec::from_path(&manifest_path)
        .with_context(|| format!("reading {}", manifest_path.display()))?;
    let config: RunConfig = read_json(&real_run.join(RUN_CONFIG), "run config")?;
    let patch = replay_patch(manifest.topology, config.config.as_ref()).patch;
    let spec = detector_spec(&manifest, patch.as_ref())?;
    let views = twin::run_views(&out.join(RUN), &spec, &data, Some(CALIBRATION_RS))?;

    let ids: Vec<&str> = spec.cameras.iter().map(|c| c.id.as_str()).collect();
    let gt_ids: Vec<&str> = gt.cameras.iter().map(|c| c.id.as_str()).collect();
    ensure!(
        ids == gt_ids,
        "the replay's ground truth has cameras {gt_ids:?}, its manifest {ids:?}"
    );
    let cameras: Vec<TwinCamera> = gt
        .cameras
        .iter()
        .map(|c| TwinCamera {
            id: c.id.clone(),
            params: c.params.clone(),
            resolution: c.resolution,
            cam_se3_rig: c.cam_se3_rig.unwrap_or_else(Isometry3::identity),
            laser_plane: None,
        })
        .collect();
    let models: Vec<CameraModel> = cameras
        .iter()
        .map(|c| c.params.build())
        .collect::<std::result::Result<_, _>>()?;

    let board = replay_target(&spec.target)?;
    ensure!(
        board.points.len() == gt.target.points.len()
            && board.points.iter().zip(&gt.target.points).all(|(b, g)| {
                let xyz = b.xyz();
                (xyz.x - g.position_m[0]).abs() <= SAME_POINT_M
                    && (xyz.y - g.position_m[1]).abs() <= SAME_POINT_M
            }),
        "the replay's ground truth numbers its board points otherwise than its manifest"
    );

    // Each view kept is the capture whose images it read.
    let captures = views
        .paths
        .iter()
        .map(|paths| {
            let (i, path) = paths
                .iter()
                .enumerate()
                .find_map(|(i, p)| Some((i, p.as_ref()?)))
                .context("a view without an image")?;
            gt.captures
                .iter()
                .position(|c| c.views.get(i).is_some_and(|v| Path::new(&v.image) == path))
                .with_context(|| format!("{} is no capture of the ground truth", path.display()))
        })
        .collect::<Result<Vec<usize>>>()?;
    let poses: Vec<Vec<Isometry3<f64>>> = captures
        .iter()
        .map(|&c| {
            let capture = &gt.captures[c];
            capture
                .views
                .iter()
                .map(|v| {
                    v.world_se3_camera.inverse()
                        * capture.world_se3_target
                        * board.etendue_se3_calibration
                })
                .collect()
        })
        .collect();
    let robot = captures
        .iter()
        .map(|&c| {
            gt.captures[c]
                .base_se3_tcp
                .context("a replay capture without a robot pose")
        })
        .collect::<Result<Vec<_>>>()?;

    // Seen through the cover the replay drew (no blur shift: the truth is the unshifted pixel).
    let sight = Sight {
        cover: gt.target.cover,
        shifts: Vec::new(),
    };
    let found = collect(
        &views.views,
        &cameras,
        &models,
        &poses,
        &board,
        &sight,
        |i, k, p, px| {
            let truth = gt.captures[captures[k]].views[i].points.get(p)?;
            let t = truth.pixel.filter(|_| truth.visible())?;
            Some((px[0] - t[0]).powi(2) + (px[1] - t[1]).powi(2))
        },
    )?;
    ensure!(
        !found.features.is_empty(),
        "the replay in {} detected no feature with a blur",
        out.display()
    );
    Ok(RunFeatures {
        dataset: spec
            .description
            .clone()
            .unwrap_or_else(|| out.display().to_string()),
        target: spec.target.clone(),
        cameras,
        views: views.views.len(),
        features: found.features,
        without_blur: found.without_blur,
        expected: found.expected,
        detected: found.detected,
        geometry: Vec::new(),
        corrections: None,
        corrected_poses: robot.clone(),
        recorded_poses: robot,
        sight,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A replay kept on disk (`ETENDUE_REPLAY`, `etendue real replay -o`'s folder) of the real run
    /// in `ETENDUE_REPLAY_RUN`: every feature lies on a visible true pixel, and the detection maps
    /// cover what the replay's report counts.
    ///
    /// `ETENDUE_REPLAY=<dir> ETENDUE_REPLAY_RUN=<run> cargo test -p etendue-cli replay_features_of -- --ignored --nocapture`
    #[test]
    #[ignore = "a replay on disk (ETENDUE_REPLAY, ETENDUE_REPLAY_RUN)"]
    fn replay_features_of_a_kept_replay() {
        let var = |k| std::path::PathBuf::from(std::env::var_os(k).unwrap());
        let found = replay_features(&var("ETENDUE_REPLAY"), &var("ETENDUE_REPLAY_RUN")).unwrap();
        assert!(found.features.iter().all(|f| f.residual_px2.is_some()));
        let rms = (found
            .features
            .iter()
            .filter_map(|f| f.residual_px2)
            .sum::<f64>()
            / found.features.len() as f64)
            .sqrt();
        assert!(rms < 0.5, "detection RMS against truth {rms} px");
        for (i, c) in found.cameras.iter().enumerate() {
            let detected: usize = found.detected[i].iter().map(Vec::len).sum();
            let expected: usize = found.expected[i].iter().map(Vec::len).sum();
            println!("{}: {detected} detected of {expected} expected", c.id);
        }
        println!("{} views, detection RMS {rms:.4} px", found.views);
    }
}
