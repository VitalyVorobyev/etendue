//! The laser planes of a rig on a frozen rig calibration (calibration-rs's
//! `rig_laserline_device`), with the truth's cameras, rig and target poses as that calibration.
//!
//! It is the twin's workflow for a real laser stage of this kind (P20d2): the real stage froze a
//! rig hand-eye calibration, so the twin's freezes its truth, which is that calibration. Only the
//! planes are estimated; their σ is conditional on the frozen calibration, as the real stage's is
//! when its upstream export carries no covariance. No procedure names it: `calibrate` runs it for
//! a ground truth whose topology is `rig_laserline_device` (a twin's).

use anyhow::Result;
use etendue_synth::observe::Observations;
use nalgebra::Isometry3;
use serde_json::json;
use vision_calibration_core::{CameraParams, Pt2};
use vision_calibration_pipeline::common::RigLaserlineView;
use vision_calibration_pipeline::rig_laserline_device::{
    RigLaserlineDataset, RigLaserlineDeviceConfig, RigLaserlineDeviceInput,
    RigLaserlineDeviceProblem, RigUpstreamCalibration, run_calibration,
};
use vision_calibration_pipeline::session::CalibrationSession;

use super::compare::{plane_rows, reprojection_row};
use super::observations::{correspondences, laser_pixels, used_views};
use super::report::{Estimate, Plane, Report, Workflow};
use super::truth::Truth;
use super::upstream::{camera_of, config, exported, plane_of, predicted, residuals, sizes};
use super::workflows::{Solved, finish};
use super::{CoverModel, pattern_apexes, workflow_cover};

/// Calibrate each camera's laser plane on the truth's rig: the views where a camera sees the
/// target, their laser pixels, and the truth's cameras, `cam_se3_rig` and target poses frozen (in
/// calibration-rs's frames, the rig the reference camera's). The rows are the target's mean
/// reprojection error (an echo: nothing it depends on is solved) and the planes.
///
/// # Errors
///
/// No view, or a calibration-rs failure (a camera with no laser pixels, a plane the pixels do not
/// determine).
pub(crate) fn rig_laser_device(
    truth: &Truth,
    obs: &Observations,
    gated: bool,
    cover_model: Option<CoverModel>,
) -> Result<Report> {
    let gt = truth.gt;
    let n = gt.cameras.len();
    let all: Vec<usize> = (0..n).collect();
    let used = used_views(obs, |c| {
        c.views.iter().any(|v| correspondences(v).is_some())
    });
    // calibration-rs's rig frame is the reference camera's.
    let rig_se3_ref = truth.cam_se3_rig[0].inverse();
    let cam_se3_ref: Vec<Isometry3<f64>> =
        truth.cam_se3_rig.iter().map(|x| x * rig_se3_ref).collect();
    let mut views = Vec::with_capacity(used.len());
    let mut ref_se3_target = Vec::with_capacity(used.len());
    let (mut points, mut pixels) = (0, 0);
    for &k in &used {
        let capture = &gt.captures[k];
        let world_se3_ref = capture.views[0].world_se3_camera;
        ref_se3_target.push(world_se3_ref.inverse() * capture.world_se3_target);
        let observed = &obs.captures[k].views;
        let cameras: Vec<_> = observed.iter().map(correspondences).collect();
        let lasers: Vec<Option<Vec<Pt2>>> = observed
            .iter()
            .map(|v| laser_pixels(v).map(|px| px.iter().map(|p| Pt2::new(p[0], p[1])).collect()))
            .collect();
        points += cameras.iter().flatten().map(|c| c.len()).sum::<usize>();
        pixels += lasers.iter().flatten().map(Vec::len).sum::<usize>();
        views.push(RigLaserlineView::new(cameras, lasers));
    }
    let count = views.len();
    let mut upstream = RigUpstreamCalibration::new(
        gt.cameras
            .iter()
            .map(|c| c.params.clone())
            .collect::<Vec<CameraParams>>(),
        cam_se3_ref.clone(),
        ref_se3_target,
    );
    // The cover as a laserline device takes it: the dataset's, stated, the line where the
    // dataset has it; with the lasers' apexes for a line on the pattern under it.
    let stage_cover = workflow_cover(
        etendue_scene::Problem::LaserlineDevice,
        gt.target.cover.as_ref(),
        gt.target.laser_scatter,
        cover_model,
    )?;
    let apexes = pattern_apexes(stage_cover.as_ref(), truth, &all)?;
    if let (Some(spec), Some(cover)) = (stage_cover, gt.target.cover) {
        upstream = upstream
            .with_target_cover(Some(cover))
            .with_laser_scatter(spec.laser_scatter);
    }
    let mut session = CalibrationSession::<RigLaserlineDeviceProblem>::new();
    session.set_input(RigLaserlineDeviceInput::new(
        RigLaserlineDataset::new(views, n)?,
        upstream,
    ))?;
    session.set_config(config::<RigLaserlineDeviceConfig>(
        &apexes.map_or_else(|| json!({}), |a| json!({ "laser_apexes_cam": a })),
    )?)?;
    run_calibration(&mut session)?;
    let export = session.export()?;
    let (json, quality) = exported(&export, &sizes(truth, &all))?;
    let cameras = gt
        .cameras
        .iter()
        .zip(&cam_se3_ref)
        .map(|(c, x)| camera_of(&c.params, &c.id, *x))
        .collect::<Result<Vec<_>>>()?;
    let planes: Vec<Option<Plane>> = (0..n)
        .map(|i| export.laser_planes_cam.get(i).map(plane_of))
        .collect();
    let mut rows = vec![reprojection_row(export.mean_reproj_error)];
    for (i, plane) in planes.iter().enumerate() {
        if let (Some(e), Some(t)) = (plane, truth.plane(i)) {
            rows.extend(plane_rows(e, t, &gt.cameras[i].id));
        }
    }
    Ok(finish(
        truth,
        obs,
        gated,
        Solved {
            workflow: Workflow::RigLaserlineDevice,
            cameras: all,
            rows,
            counts: (count, points, pixels),
            residuals: residuals(&export.diagnostics, export.mean_reproj_error, n),
            estimate: Estimate {
                cameras,
                handeye: None,
                laser_planes: planes,
                offsets: None,
            },
            target: None,
            export: json,
            views: used,
            quality,
            uncertainty: predicted(&export.uncertainty),
            rig_se3_target: export.rig_se3_target.clone(),
        },
    ))
}
