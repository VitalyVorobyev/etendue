//! `etendue real replay` (P24d): a real calibration's cell rebuilt, lit, imaged and calibrated.
//!
//! [`replay`] takes a run `etendue real calibrate` kept and a [`PhotometricCell`]:
//! 1. the truth is the run's calibration: cameras, rig, hand-eye and target pose, and the robot
//!    poses of the views it took ([`super::twin::run_views`], [`super::twin::calibrated`]);
//! 2. the cell's scene ([`cell`]): those cameras with their calibrated models, the target drawn
//!    where calibration-rs's target frame puts it ([`target`]), the cell's surface and light
//!    table; the robot posed by its recorded poses, or by the poses as the calibration corrected
//!    them ([`RobotPoses`], [`poses`]);
//! 3. the ground truth (`gt.json`) from that scene, and a photometric render at every recorded
//!    pose: each camera's optics a thin lens with its calibrated focal length (`etendue-core`
//!    `optics::equivalent`), automatic exposure per camera, adaptive sampling off;
//! 4. the images as a calibration-rs dataset ([`dataset`]), calibrated exactly as the real data
//!    was: calibration-rs's detectors, the dataset runner, the run's configuration changes, with
//!    the replay's cover setting ([`CoverModel`]) in place of the run's;
//! 5. `replay_report.json` ([`report`]): the images' levels and detections ([`images`]), the
//!    calibration against its truth, the real run's residuals, and gate G24.4's closure check.
//!
//! Out of the output folder: `scene.json`, `baked.json`, `photometric.json` (which re-render it:
//! `etendue render scene.json baked.json --photometric photometric.json --ambient <cell's>`),
//! `gt.json`, `job.json`, `photometric_report.json`, `dataset/` (`dataset.toml`, the poses, the
//! images), `run/` (the replay's calibration, kept like a real run), `replay_report.json`.

mod blur;
mod cell;
mod compare;
mod dataset;
#[cfg(test)]
mod diagnose;
mod document;
#[cfg(test)]
mod geometry;
#[cfg(test)]
mod glare;
mod images;
mod patch;
mod poses;
mod principal_point;
#[cfg(test)]
mod recalibrate;
#[cfg(test)]
mod rejudge;
#[cfg(test)]
mod repeatability;
mod report;
mod target;
#[cfg(test)]
mod tests;
mod views;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use etendue_core::optics::thin_lens_optics;
use etendue_scene::TargetGeometry;
use etendue_synth::dataset::{EmitOptions, RecordedRobot, emit_scene_with};
use etendue_synth::occlusion::Occluders;
use etendue_synth::photometry::Photometric;
use nalgebra::Isometry3;
use serde_json::Value;
use vision_calibration_dataset::{DatasetSpec, ProblemKind, TargetCoverSpec};
use vision_calibration_detect::FsDetectionCache;
use vision_calibration_pipeline::dataset_runner::camera_image_sizes;

use blur::replay_blur;
pub use blur::{
    CameraBlurOverride, CellBlur, CellFocus, DEFAULT_BLUR_SUPERSAMPLE, FocusFrom, ResolvedBlur,
    turn,
};
pub use cell::station_se3_rig;
use compare::calibrate_replay;
#[cfg(test)]
use compare::compare_replay;
pub use document::{
    AsCaptured, Auto, CELL_VERSION, COVER_MIN_SAMPLES, CellOptics, CellRender, CellSurface,
    CellTarget, LightTable, Noise, PhotometricCell, Placement, PlacementFrame, ReadCell, TableKind,
    cover_samples_note, read_cell,
};
pub use patch::{ReplayPatch, replay_patch};
pub use poses::{StationCamera, StationGeometry};
pub use report::{
    CLOSURE_HANDEYE_DEG, CLOSURE_HANDEYE_MM, CLOSURE_REPROJECTION_RMS_PX, CameraErrors, Closure,
    CoverModel, CoverReport, REPLAY_REPORT, REPLAY_REPORT_VERSION, ReplayBlur, ReplayCalibration,
    ReplayCamera, ReplayReport, ResidualStats, RobotPoses,
};
pub use target::{MAPPING_TOLERANCE_M, ReplayTarget, replay_target};
pub use views::{DetectedFeature, ReplayImage, replay_images};

use super::{DETECTIONS, DatasetSource, calibrate_with, twin};
use crate::calibrate::{RUN_CONFIG, RUN_REPORT, RUN_RESULT, Run, RunConfig, Workflow};
use crate::load::{load, read_json};
use crate::progress::{Cancelled, Control};
use crate::render::photometric::{PhotometricDocument, PhotometricReport, SensorSource};
use crate::render::{self, Blender, RenderOptions};

/// The supersampling of a replay without blur: 1, as the twin's gates (R1, T1, P1) were
/// measured, not the render's default (2 since P29 step 1d).
const SHARP_SUPERSAMPLE: f64 = 1.0;

/// How [`replay`] runs.
#[derive(Clone, Debug)]
pub struct ReplayOptions {
    /// The output folder.
    pub output: PathBuf,
    /// Cycles samples per pixel (the cell's by default).
    pub samples: Option<u32>,
    /// Render on the CPU.
    pub cpu: bool,
    /// The cover the calibration models (`stated` with a cover in the cell, else `none`).
    pub cover_model: Option<CoverModel>,
    /// The robot poses the views are posed by (recorded by default).
    pub robot_poses: RobotPoses,
}

/// The real run a replay replays.
struct RealRun {
    source: DatasetSource,
    spec: DatasetSpec,
    sizes: Vec<[u32; 2]>,
    ids: Vec<String>,
    report: crate::calibrate::Report,
    poses: Vec<Isometry3<f64>>,
    truth: twin::Calibrated,
    config: Option<Value>,
    device_spec: Option<PathBuf>,
}

fn read_run(run: &Path) -> Result<RealRun> {
    let config: RunConfig = read_json(&run.join(RUN_CONFIG), "run config")?;
    let device_spec = config.device_spec_path(run);
    let Some(source) = config.real else {
        bail!(
            "{} is not a real dataset's run (`etendue real calibrate` keeps one)",
            run.display()
        );
    };
    let kept: Run = read_json(&run.join(RUN_REPORT), "run report")?;
    let report = kept
        .reports
        .into_iter()
        .next()
        .context("the run has no report")?;
    let summary = report
        .real
        .as_ref()
        .context("the run's report is not a real one")?;
    let made_by = summary.calibration_rs.clone();
    twin::refuse_other_release(run, made_by.as_deref())?;
    let manifest = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let spec = super::detector_spec(&manifest, config.config.as_ref())?;
    let base = source.base_dir();
    let sizes = camera_image_sizes(&spec, &base)
        .with_context(|| format!("reading the images of {}", source.name()))?;
    let export: Value = read_json(&run.join(RUN_RESULT), "calibration result")?;
    // A distortion-aware run's views are rebuilt from its plain detections: replayed only when
    // they are the views its result used.
    let views = twin::run_views(run, &spec, &base, made_by.as_deref())?;
    twin::check_views(
        run,
        &views,
        summary.usable_views,
        &export,
        super::distortion_aware(&spec),
    )?;
    let views = views.views;
    let poses = views
        .iter()
        .map(|v| v.base_se3_tcp.context("a view without a robot pose"))
        .collect::<Result<Vec<_>>>()?;
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    let truth = twin::calibrated(spec.topology, &ids, &sizes, &export)?;
    Ok(RealRun {
        source,
        spec,
        sizes,
        ids,
        report,
        poses,
        truth,
        device_spec,
        config: config.config,
    })
}

/// Build a viewable 3D [`etendue_scene::SceneSpec`] and [`etendue_scene::BakedScenario`] from a kept real calibration run (`run`),
/// using an optional `table` (defaults to an indirect annular station for multi-camera rigs).
///
/// # Errors
///
/// If the real run does not read, has no robot poses, or its target cannot be drawn.
pub fn preview_scene(
    run: &Path,
    table: Option<&LightTable>,
) -> Result<(etendue_scene::SceneSpec, etendue_scene::BakedScenario)> {
    let real = read_run(run)?;
    let target = replay_target(&real.spec.target)?;
    let surface = etendue_scene::SurfaceSpec {
        white_reflectance: 0.72,
        black_reflectance: 0.05,
        specular: None,
        cover: None,
    };
    let eye_in_hand = matches!(
        real.truth.handeye,
        Some(etendue_synth::dataset::GtHandeye::EyeInHand { .. })
    );
    let default_table = LightTable {
        inner_radius_m: 0.157,
        outer_radius_m: 0.295,
        power_w: 15.0,
        placement: Placement::default(),
        kind: if real.truth.cameras.len() > 1 {
            TableKind::IndirectAnnular {
                bowl_rise_m: if eye_in_hand { 0.048 } else { 0.075 },
                side_wall_height_m: if eye_in_hand { 0.025 } else { 0.039 },
                baffle_height_m: if eye_in_hand { 0.045 } else { 0.071 },
                reflector_albedo: 0.955,
                sector_weights: None,
            }
        } else {
            TableKind::FlatAnnulus
        },
    };
    let built = cell::replay_scene(
        &real.truth.cameras,
        real.truth.handeye.as_ref(),
        &target,
        &target,
        &surface,
        table.unwrap_or(&default_table),
        &real.poses[0],
    )?;
    let baked = poses::bake(&built.scene, &real.poses)?;
    Ok((built.scene, baked))
}

/// Replay the real run in `run` in the cell `cell_path` (module docs), rendering with `blender`.
///
/// # Errors
///
/// A run or cell that does not read, a topology without robot poses (a laser stage on a frozen
/// rig calibration), a target that cannot be drawn, a cover the workflow refuses, or a failed
/// render; cancellation through `ctl`. A calibration of the replay that fails is not an error:
/// the report holds the images' statistics and [`ReplayReport::calibration_error`].
#[allow(clippy::too_many_lines)]
pub fn replay(
    run: &Path,
    cell_path: &Path,
    options: &ReplayOptions,
    blender: &Blender,
    ctl: &Control,
) -> Result<ReplayReport> {
    let ReadCell {
        cell,
        sensor,
        surface,
    } = read_cell(cell_path)?;
    let real = read_run(run)?;
    let mut notes = Vec::new();
    let workflow = match real.spec.topology {
        t @ (ProblemKind::SingleCamHandeye | ProblemKind::RigHandeye) => t,
        ProblemKind::RigHandeyeLaserline => {
            notes.push(
                "a laser workflow: the replay renders and calibrates the target images only \
                 (rig hand-eye), not the laser images, with the hand-eye part of the run's \
                 configuration changes"
                    .to_owned(),
            );
            ProblemKind::RigHandeye
        }
        other => bail!(
            "a {other:?} run cannot be replayed: a replay poses the cell by the robot poses of a \
             hand-eye calibration (single_cam_handeye, rig_handeye, rig_handeye_laserline)"
        ),
    };

    // The cover the calibration models.
    let cell_cover = surface.cover.as_ref();
    let model = options.cover_model.unwrap_or(if cell_cover.is_some() {
        CoverModel::Stated
    } else {
        CoverModel::None
    });
    let manifest_cover = match (model, cell_cover) {
        (CoverModel::None, _) => None,
        (_, None) => bail!("`--cover-model {model:?}` needs a cover in the cell's surface"),
        (CoverModel::Estimate, Some(_)) if workflow == ProblemKind::SingleCamHandeye => bail!(
            "calibration-rs's single-camera hand-eye workflow takes a cover of stated thickness \
             only (one camera does not determine it): replay this run with `--cover-model \
             stated` or `none`"
        ),
        (CoverModel::Stated, Some(c)) => {
            Some(TargetCoverSpec::stated(c.thickness_m).with_refractive_index(c.refractive_index))
        }
        (CoverModel::Estimate, Some(c)) => Some(
            TargetCoverSpec::estimated(c.thickness_m).with_refractive_index(c.refractive_index),
        ),
    };
    let ReplayPatch { patch, run_cover } = replay_patch(real.spec.topology, real.config.as_ref());
    if let (Some(stated), None) = (&run_cover, cell_cover) {
        let warning = format!(
            "WARNING: the real run's calibration models a cover over the target ({stated}), but \
             the cell draws none: the replay's images lack the cover's refraction, its \
             longitudinal shift of the focus and its reflections, so their blur and detections \
             are not the real cell's; give the cell's `surface` the run's `cover` (`etendue real \
             blur` writes it)"
        );
        eprintln!("{warning}");
        notes.push(warning);
    }

    // The robot poses, as recorded or as the calibration corrected them.
    let poses = match options.robot_poses {
        RobotPoses::Recorded => real.poses.clone(),
        RobotPoses::Corrected => {
            if real.truth.robot_deltas.is_empty() {
                notes.push(
                    "the real calibration did not refine the robot poses: the corrected poses are \
                     the recorded ones"
                        .to_owned(),
                );
            }
            twin::robot::corrected(&real.poses, &real.truth.robot_deltas)
        }
    };

    // The scene, its captures and its truth.
    let captured = replay_target(&real.spec.target)?;
    let (drawn, same_target) = match &cell.target {
        CellTarget::AsCaptured(_) => (captured.clone(), true),
        CellTarget::Geometry(TargetGeometry::Board { board }) => (replay_target(board)?, false),
        CellTarget::Geometry(_) => {
            bail!("a cell's own target must be a `board` (calibration-rs's target)")
        }
    };
    let built = cell::replay_scene(
        &real.truth.cameras,
        real.truth.handeye.as_ref(),
        &captured,
        &drawn,
        &surface,
        &cell.table,
        &poses[0],
    )?;
    let baked = poses::bake(&built.scene, &poses)?;
    let out = &options.output;
    std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    write(out, "scene.json", &built.scene)?;
    write(out, "baked.json", &baked)?;
    let loaded = load(&out.join("scene.json"))?;
    let bundle = emit_scene_with(
        &loaded.scene,
        &baked,
        &[],
        &loaded.prints,
        &EmitOptions::STANDARD,
        &Occluders::none(),
        Some(&RecordedRobot {
            robot: "real".to_owned(),
            base: cell::BASE.to_owned(),
            tcp: cell::TCP.to_owned(),
        }),
    )?;
    write(out, "gt.json", &bundle.gt)?;

    // The photometric sensor: each camera a thin lens with its calibrated focal length.
    let pitch = cell.optics.pixel_pitch_m.unwrap_or(sensor.pixel_pitch_m);
    let focus = match cell.optics.focus_distance_m {
        Some(d) => d,
        None => {
            let v0 = real
                .truth
                .cameras
                .iter()
                .map(|c| (c.params.intrinsics.fx * c.params.intrinsics.fy).sqrt() * pitch)
                .sum::<f64>()
                / real.truth.cameras.len() as f64;
            poses::median_target_depth(&baked, &real.ids)? + v0
        }
    };
    let optics = real
        .truth
        .cameras
        .iter()
        .map(|c| {
            let o = thin_lens_optics(&c.params, pitch, cell.optics.f_number, focus)
                .with_context(|| format!("camera `{}`'s optics", c.id))?;
            Ok((c.id.clone(), o))
        })
        .collect::<Result<BTreeMap<_, _>>>()?;
    // The blur (cell version 2): each camera's optics of defocus, over its calibrated pinhole.
    let blur_section = cell.blur.as_ref().filter(|b| b.enabled);
    let blurs = match blur_section {
        Some(b) => {
            let cameras: Vec<_> = real
                .truth
                .cameras
                .iter()
                .map(|c| (c.id.clone(), c.params.clone()))
                .collect();
            b.resolve(&cameras, pitch, cell.optics.f_number, focus)?
        }
        None => BTreeMap::new(),
    };
    let mut part = sensor.clone();
    part.pixel_pitch_m = pitch;
    let photometric = Photometric {
        sensor: part,
        wavelength_nm: cell.wavelength_nm,
        lens_transmission: cell.lens_transmission,
        exposure: cell.exposure,
        bits: Some(cell.render.bits),
        gain_dn_per_electron: None,
        black_level_dn: 0.0,
        prnu: 0.0,
        rgb_weights: [0.2126, 0.7152, 0.0722],
        seed: 0,
        noiseless: cell.render.noise == Noise::Off,
        optics: optics.clone(),
        blur: blurs
            .iter()
            .map(|(id, r)| (id.clone(), r.blur.clone()))
            .collect(),
        laser_frame: None,
    };
    let document: PhotometricDocument = photometric
        .clone()
        .try_map_sensor(|s| Ok::<_, std::convert::Infallible>(SensorSource::Part(s)))?;
    write(out, "photometric.json", &document)?;

    // The render, into the dataset folder.
    let samples = options.samples.unwrap_or(cell.render.samples);
    let supersample = blur_section.map_or(SHARP_SUPERSAMPLE as u32, |b| b.supersample);
    notes.extend(cover_samples_note(
        cell_cover.is_some(),
        samples,
        supersample,
    ));
    let data = out.join("dataset");
    render::run(
        &loaded,
        &baked,
        blender,
        &RenderOptions {
            output: data.clone(),
            samples,
            seed: render::DEFAULT_SEED,
            cpu: options.cpu,
            supersample: blur_section.map_or(SHARP_SUPERSAMPLE, |b| f64::from(b.supersample)),
            exposure: render::DEFAULT_EXPOSURE,
            ambient: Some(cell.ambient_radiance),
            cameras: Vec::new(),
            sensor: None,
            photometric: Some(photometric),
            laser_ambient: render::DEFAULT_LASER_AMBIENT,
            enclosure_light: render::EnclosureLight::FinalGather,
            reuse: None,
        },
        ctl,
    )?;
    for name in [render::photometric::REPORT, "job.json"] {
        std::fs::rename(data.join(name), out.join(name))
            .with_context(|| format!("moving {name}"))?;
    }
    let exr = data.join("exr");
    if exr.is_dir() {
        std::fs::remove_dir_all(&exr).with_context(|| format!("removing {}", exr.display()))?;
    }

    // The dataset, calibrated as the real one was.
    let manifest = dataset::write_dataset(
        &data,
        &real.spec,
        workflow,
        drawn_board(&drawn)?,
        manifest_cover,
        &poses,
    )?;
    let source = DatasetSource {
        id: None,
        manifest: manifest.to_string_lossy().into_owned(),
    };
    let run_dir = out.join("run");
    let calibrated = calibrate_replay(
        &real,
        &source,
        patch.as_ref(),
        &run_dir,
        workflow,
        same_target,
        match (model, cell_cover) {
            (CoverModel::Estimate, Some(c)) => Some(c.thickness_m),
            _ => None,
        },
        ctl,
    );
    // A calibration that fails is a result too (the images may not determine the cell); one
    // cancelled is not.
    let (calibration, calibration_error) = match calibrated {
        Ok(c) => (Some(c), None),
        Err(e) if e.is::<Cancelled>() => return Err(e),
        Err(e) => (None, Some(format!("{e:#}"))),
    };

    // What the images show: through each camera's lens where a distortion-aware calibration
    // detected it so.
    let first_pass = match &calibration {
        Some(_) => read_json::<Run>(&run_dir.join(RUN_REPORT), "the replay's run report")?
            .reports
            .into_iter()
            .next()
            .and_then(|r| r.real)
            .and_then(|s| s.first_pass),
        None => None,
    };
    let replay_spec = super::detector_spec(&DatasetSpec::from_path(&manifest)?, patch.as_ref())?;
    let cache = FsDetectionCache::new(run_dir.join(DETECTIONS));
    let photo: PhotometricReport =
        read_json(&out.join(render::photometric::REPORT), "photometric report")?;
    let cameras = real
        .ids
        .iter()
        .enumerate()
        .map(|(i, id)| {
            let lens = match &first_pass {
                Some(f) => f.detection_lens(i)?,
                None => None,
            };
            let stats = images::camera_stats(
                &data,
                &replay_spec,
                &bundle.gt,
                &drawn,
                i,
                &cache,
                lens.as_ref(),
            )?;
            let exposed = photo
                .cameras
                .iter()
                .find(|c| &c.camera == id)
                .with_context(|| format!("camera `{id}` is not in the photometric report"))?;
            Ok(ReplayCamera {
                camera: id.clone(),
                optics: optics[id].clone(),
                exposure: exposed.exposure,
                saturated_fraction: exposed.saturated_fraction,
                white_dn: stats.white_dn,
                black_dn: stats.black_dn,
                michelson: stats.michelson,
                features_detected: stats.detected,
                features_expected: stats.expected,
                detection_rms_px: stats.detection_rms_px,
                blur: blurs
                    .get(id)
                    .map(|r| {
                        let params = &real
                            .truth
                            .cameras
                            .iter()
                            .find(|c| &c.id == id)
                            .expect("a blurred camera is a run camera")
                            .params;
                        replay_blur(r, params, cell.wavelength_nm)
                    })
                    .transpose()?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let station = if built.station {
        let extent = drawn.geometry.extent_m().unwrap_or([0.0, 0.0]);
        Some(poses::station_geometry(
            &baked,
            &real.ids,
            extent,
            cell.table.inner_radius_m,
        )?)
    } else {
        None
    };
    let closure = Closure::of_cell(
        calibration.as_ref(),
        model,
        cell_cover.is_some(),
        cell.render.noise,
    );
    let focus_from_cell = cell.optics.focus_distance_m.is_some();
    let blur = compare_blur(run, out, &cell, pitch, &blurs, &mut notes);
    let report = ReplayReport {
        version: REPLAY_REPORT_VERSION,
        dataset: real.source.id.clone().unwrap_or_else(|| {
            real.source
                .manifest()
                .file_name()
                .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
        }),
        real_workflow: real.report.workflow,
        workflow: if workflow == ProblemKind::SingleCamHandeye {
            Workflow::SingleCamHandeye
        } else {
            Workflow::RigHandeye
        },
        views: poses.len(),
        robot_poses: options.robot_poses,
        cell,
        cover: CoverReport {
            model,
            cell_thickness_m: cell_cover.map(|c| c.thickness_m),
            run_config: run_cover,
        },
        station,
        focus_distance_m: focus,
        focus_from_cell,
        cameras,
        calibration,
        calibration_error,
        real: (&real.report.residuals).into(),
        blur,
        closure,
        notes,
        first_pass,
    };
    write(out, REPLAY_REPORT, &report)?;
    Ok(report)
}

/// The replay's blur against the real run's ([`super::compare_runs`]), if the real run measured
/// its blur (whether or not the replay's calibration succeeded); why not in `notes` otherwise.
fn compare_blur(
    run: &Path,
    replay: &Path,
    cell: &PhotometricCell,
    pitch: f64,
    blurs: &BTreeMap<String, ResolvedBlur>,
    notes: &mut Vec<String>,
) -> Option<super::BlurComparison> {
    let render_f_number = blurs
        .iter()
        .filter_map(|(id, r)| Some((id.clone(), r.blur.optics.as_ref()?.lens.f_number)))
        .collect();
    let fixed = super::StatedOptics {
        f_number: cell.optics.f_number,
        pixel_pitch_m: pitch,
        wavelength_m: cell.wavelength_nm * 1e-9,
    };
    super::compare_runs(
        run,
        replay,
        fixed,
        &render_f_number,
        &super::BlurOptions::default(),
    )
    .map_err(|e| notes.push(format!("no blur comparison with the real run: {e:#}")))
    .ok()
}

/// The board of a drawn target.
fn drawn_board(t: &ReplayTarget) -> Result<&vision_calibration_dataset::TargetSpec> {
    match &t.geometry {
        TargetGeometry::Board { board } => Ok(board),
        _ => bail!("a replay draws `board` targets only"),
    }
}

fn write<T: serde::Serialize>(dir: &Path, name: &str, value: &T) -> Result<()> {
    let path = dir.join(name);
    std::fs::write(&path, serde_json::to_string_pretty(value)? + "\n")
        .with_context(|| format!("writing {}", path.display()))
}
