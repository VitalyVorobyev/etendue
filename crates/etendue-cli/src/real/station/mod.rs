//! `etendue real station`: a real calibration's rig as a library component.
//!
//! [`station`] reads a run `etendue real calibrate` kept and writes the rig it calibrated as a
//! library rig ([`etendue_scene::RigDesign`]) whose units are the ones as built:
//! - **the frame** is the rig's symmetric one ([`frame`]): the pupils' centroid at the origin,
//!   the mean viewing direction along +Z, camera 0 on +X. A station places the rig by it;
//! - **the cameras** are the calibrated ones. Without stated optics each keeps its calibrated
//!   model verbatim, its frame the projection frame (the entrance pupil, ADR 0008). With stated
//!   optics ([`ThinLens`]) each is a physical camera: the thin lens that has the
//!   calibration's focal length (`etendue-core`'s `thin_lens_optics`), its frame the mechanical
//!   one behind the pupil, and its `params` what the optics derive, so the two focal lengths of
//!   the calibration become their geometric mean ([`StationSummary::focal_change`]); the
//!   principal point, the distortion and the sensor's tilt are the calibration's;
//! - **the lasers**, from the run's own laser planes or a plane file ([`PlaneFile`]: one plane
//!   per camera, in that camera's frame): each plane attached to its calibrated camera, the
//!   emitter and the fan chosen as [`lasers`] documents;
//! - **the layout** is the symmetric design nearest those units ([`layout`]).
//!
//! It also gives where the run's views put the target in that frame ([`Station::rig_se3_target`],
//! etendue's target frame), the working range they span (the default range the lasers' fans
//! cover), and the assembly check of the result (`etendue-core`'s `assembly`).

mod frame;
mod lasers;
mod layout;

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use etendue_core::assembly::{self, Assembly};
use etendue_core::from_scene::derive;
use etendue_core::optics::thin_lens_optics;
use etendue_scene::{BuiltCamera, BuiltLaser, BuiltRig, LIBRARY_VERSION, LibraryItem, RigDesign};
use etendue_synth::laser::GtPlane;
use nalgebra::{Isometry3, Point3, Vector3};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use vision_calibration_dataset::DatasetSpec;
use vision_calibration_pipeline::dataset_runner::camera_image_sizes;

pub use frame::symmetric_se3_rig;
pub use lasers::Beam;

use super::replay::replay_target;
use super::twin;
use crate::calibrate::{RUN_CONFIG, RUN_RESULT, RunConfig};
use crate::load::read_json;

/// The plane file's version.
pub const PLANE_FILE_VERSION: u32 = 1;

/// Laser planes from another calibration of the device: one per camera, each in its own
/// camera's frame (`frame` the camera's id in the run's manifest), `n̂·p + d = 0` in metres.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlaneFile {
    /// [`PLANE_FILE_VERSION`].
    pub version: u32,
    /// The planes.
    pub planes: Vec<GtPlane>,
}

/// The optics stated for every camera of the rig (the calibration does not give them).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThinLens {
    /// Pixel pitch, metres.
    pub pixel_pitch_m: f64,
    /// f-number.
    pub f_number: f64,
    /// Focus distance from the image plane, metres.
    pub focus_distance_m: f64,
}

/// How [`station`] builds the component.
#[derive(Clone, Debug)]
pub struct StationOptions {
    /// The library item's id (its file stem) and name.
    pub id: String,
    pub name: String,
    /// The cameras' optics; `None` keeps the calibrated pinholes.
    pub optics: Option<ThinLens>,
    /// A plane file; `None` takes the run's own laser planes, if it calibrated any.
    pub planes: Option<PathBuf>,
    /// The lasers' beam.
    pub beam: Beam,
    /// The heights along the rig's axis the lasers' fans cover, metres; `None` takes the range
    /// of the run's target heights.
    pub range_m: Option<[f64; 2]>,
}

/// A minimum, a mean and a maximum.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Spread {
    pub min: f64,
    pub mean: f64,
    pub max: f64,
}

impl Spread {
    fn of(values: impl Iterator<Item = f64>) -> Option<Self> {
        let v: Vec<f64> = values.collect();
        if v.is_empty() {
            return None;
        }
        Some(Self {
            min: v.iter().copied().fold(f64::INFINITY, f64::min),
            mean: v.iter().sum::<f64>() / v.len() as f64,
            max: v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        })
    }
}

/// What the lasers draw, over the working range (`etendue-core`'s `assembly`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssemblySummary {
    /// The largest angle of a stripe from its camera's image rows, degrees.
    pub max_stripe_angle_deg: f64,
    /// The triangulation angles, degrees, `[least, greatest]`.
    pub triangulation_deg: [f64; 2],
    /// The polygon's side spread, `(longest − shortest) / mean`, at the near and the far end of
    /// the range (a polygon that has nearly closed is irregular by any small offset).
    pub side_spread: Option<[f64; 2]>,
    /// The polygon's centre's largest distance from the axis, millimetres.
    pub max_centre_offset_mm: Option<f64>,
    /// The polygon's inradius at the near and the far end of the range, millimetres.
    pub inradius_mm: Option<[f64; 2]>,
    /// The heights between which every camera sees its stripe, metres.
    pub visible_m: Option<[f64; 2]>,
}

/// The rig in numbers: aggregates, for a report.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StationSummary {
    pub cameras: usize,
    pub lasers: usize,
    /// The pupils' distance from the axis, millimetres.
    pub pupil_radius_mm: Spread,
    /// The cameras' tilt to the axis, degrees.
    pub tilt_deg: Spread,
    /// With stated optics: the largest relative change of a focal length (px) from the
    /// calibrated one.
    pub focal_change: Option<f64>,
    /// Over the run's views: the target centre's height along the axis and distance from it
    /// (millimetres), and the target's tilt to the axis (degrees).
    pub target_height_mm: Option<Spread>,
    pub target_offset_mm: Option<Spread>,
    pub target_tilt_deg: Option<Spread>,
    /// The heights the lasers' fans cover, metres.
    pub range_m: Option<[f64; 2]>,
    /// The lasers' assembly over that range.
    pub assembly: Option<AssemblySummary>,
}

/// A real run's rig as a component.
#[derive(Clone, Debug)]
pub struct Station {
    /// The library rig.
    pub item: LibraryItem,
    /// Each view's target (etendue's target frame) in the rig's symmetric frame.
    pub rig_se3_target: Vec<Isometry3<f64>>,
    /// The run's target, as a manifest names it.
    pub target: vision_calibration_dataset::TargetSpec,
    pub summary: StationSummary,
}

/// The assembly of `design` over `range_m`, in numbers.
///
/// # Errors
///
/// As `assembly::check`.
pub fn assembly_summary(design: &RigDesign, range_m: [f64; 2]) -> Result<Option<AssemblySummary>> {
    const STEPS: usize = 12;
    let heights: Vec<f64> = (0..=STEPS)
        .map(|k| range_m[0] + (range_m[1] - range_m[0]) * k as f64 / STEPS as f64)
        .collect();
    let a: Assembly = assembly::check(design, &heights)?;
    let (Some(angle), Some(triangulation)) =
        (a.max_stripe_angle_rad(), a.triangulation_range_rad())
    else {
        return Ok(None);
    };
    let visible = assembly::visible_range(
        design,
        (range_m[0] * 0.25).max(1e-3),
        range_m[1] * 2.0,
        1e-3,
    )?;
    Ok(Some(AssemblySummary {
        max_stripe_angle_deg: angle.to_degrees(),
        triangulation_deg: triangulation.map(f64::to_degrees),
        side_spread: a
            .polygons
            .first()
            .zip(a.polygons.last())
            .map(|(near, far)| [near.side_spread, far.side_spread]),
        max_centre_offset_mm: a.max_centre_offset_m().map(|m| m * 1e3),
        inradius_mm: a
            .polygons
            .first()
            .zip(a.polygons.last())
            .map(|(near, far)| [near.inradius_m * 1e3, far.inradius_m * 1e3]),
        visible_m: visible,
    }))
}

/// Each view's target in the reference rig frame, as the export gives it.
fn export_target_poses(export: &Value) -> Vec<Isometry3<f64>> {
    ["rig_se3_target", "cam_se3_target"]
        .iter()
        .find_map(|key| serde_json::from_value(export.get(*key)?.clone()).ok())
        .unwrap_or_default()
}

/// The component of the rig the run in `run` calibrated (module docs).
///
/// # Errors
///
/// A folder that is not a real run's, a result that does not read as its topology's, optics no
/// thin lens gives, a plane file that does not name every camera once, or a laser its camera
/// does not image in the range.
pub fn station(run: &Path, options: &StationOptions) -> Result<Station> {
    let config: RunConfig = read_json(&run.join(RUN_CONFIG), "run config")?;
    let Some(source) = config.real else {
        bail!(
            "{} is not a real dataset's run (`etendue real calibrate` keeps one)",
            run.display()
        );
    };
    let spec = DatasetSpec::from_path(source.manifest())
        .with_context(|| format!("reading {}", source.manifest))?;
    let sizes = camera_image_sizes(&spec, &source.base_dir())
        .with_context(|| format!("reading the images of {}", source.name()))?;
    let export: Value = read_json(&run.join(RUN_RESULT), "calibration result")?;
    let ids: Vec<String> = spec.cameras.iter().map(|c| c.id.clone()).collect();
    let truth = twin::calibrated(spec.topology, &ids, &sizes, &export)?;

    // The symmetric frame, from the calibrated projection frames.
    let reference_se3_camera: Vec<Isometry3<f64>> = truth
        .cameras
        .iter()
        .map(|c| c.cam_se3_rig.inverse())
        .collect();
    let rig_se3_reference = symmetric_se3_rig(&reference_se3_camera)?;
    let rig_se3_projection: Vec<Isometry3<f64>> = reference_se3_camera
        .iter()
        .map(|p| rig_se3_reference * p)
        .collect();

    // The cameras.
    let mut focal_change: Option<f64> = None;
    let mut cameras = Vec::with_capacity(truth.cameras.len());
    for (c, projection) in truth.cameras.iter().zip(&rig_se3_projection) {
        cameras.push(match &options.optics {
            None => BuiltCamera {
                rig_se3_camera: *projection,
                params: c.params.clone(),
                resolution: c.resolution,
                optics: None,
            },
            Some(o) => {
                let optics =
                    thin_lens_optics(&c.params, o.pixel_pitch_m, o.f_number, o.focus_distance_m)
                        .with_context(|| format!("camera `{}`", c.id))?;
                let (pinhole, mech_se3_projection) = derive(&optics, &c.params)?;
                let (k, d) = (&c.params.intrinsics, &pinhole.intrinsics);
                let change = ((d.fx - k.fx) / k.fx)
                    .abs()
                    .max(((d.fy - k.fy) / k.fy).abs());
                focal_change = Some(focal_change.map_or(change, |m| m.max(change)));
                BuiltCamera {
                    rig_se3_camera: projection * mech_se3_projection.inverse(),
                    params: pinhole,
                    resolution: c.resolution,
                    optics: Some(optics),
                }
            }
        });
    }

    // The target's poses, and the range they span.
    let target = replay_target(&spec.target)?;
    let calibration_se3_etendue = target.etendue_se3_calibration.inverse();
    let rig_se3_target: Vec<Isometry3<f64>> = export_target_poses(&export)
        .iter()
        .map(|p| rig_se3_reference * p * calibration_se3_etendue)
        .collect();
    let centres: Vec<Vector3<f64>> = rig_se3_target
        .iter()
        .map(|p| p.translation.vector)
        .collect();
    let target_height = Spread::of(centres.iter().map(|c| c.z));
    let range_m = options
        .range_m
        .or(target_height.map(|h| [h.min, h.max]))
        .filter(|r| r[1] > r[0] && r[0] > 0.0);

    // The lasers.
    let planes: Vec<Option<GtPlane>> = match &options.planes {
        Some(path) => {
            let file: PlaneFile = read_json(path, "laser planes")?;
            ensure!(
                file.version == PLANE_FILE_VERSION,
                "{}: plane file version {}; this etendue reads version {PLANE_FILE_VERSION}",
                path.display(),
                file.version
            );
            ids.iter()
                .map(|id| {
                    let mut own = file.planes.iter().filter(|p| &p.frame == id);
                    match (own.next(), own.next()) {
                        (Some(p), None) => Ok(Some(p.clone())),
                        (None, _) => bail!("{}: no plane for camera `{id}`", path.display()),
                        _ => bail!("{}: two planes for camera `{id}`", path.display()),
                    }
                })
                .collect::<Result<_>>()?
        }
        None => truth
            .cameras
            .iter()
            .map(|c| c.laser_plane.clone())
            .collect(),
    };
    let mut built_lasers: Vec<BuiltLaser> = Vec::new();
    if planes.iter().any(Option::is_some) {
        ensure!(
            planes.iter().all(Option::is_some),
            "a rig's lasers are one per camera: some cameras of the run have no laser plane"
        );
        let Some(range) = range_m else {
            bail!(
                "the lasers' fans need a working range: give --range-m (the run has no target poses)"
            );
        };
        for (i, plane) in planes.iter().flatten().enumerate() {
            let model = truth.cameras[i]
                .params
                .build()
                .map_err(|e| anyhow::anyhow!("camera `{}`: {e}", ids[i]))?;
            // A plane is calibrated against the projection frame, whatever the optics stated.
            let in_rig = plane.moved("rig", &rig_se3_projection[i]);
            let viewer = lasers::Viewer {
                rig_se3_camera: &rig_se3_projection[i],
                model: &model,
                resolution: truth.cameras[i].resolution,
            };
            built_lasers.push(
                lasers::laser(&in_rig, &viewer, range, &options.beam)
                    .with_context(|| format!("the laser of camera `{}`", ids[i]))?,
            );
        }
    }

    let mid_range = range_m.map_or(0.5, |r| 0.5 * (r[0] + r[1]));
    let design = RigDesign {
        layout: layout::nominal(&cameras, &built_lasers, mid_range),
        as_built: Some(BuiltRig {
            cameras,
            lasers: built_lasers,
        }),
    };
    let lasers = design.as_built.as_ref().map_or(0, |b| b.lasers.len());
    let assembly = match range_m {
        Some(range) if lasers > 0 => assembly_summary(&design, range)?,
        _ => None,
    };
    let axis_tilt = |p: &Isometry3<f64>| {
        // The target faces its +Z; a target square to the axis faces the rig, −Z.
        (-(p.rotation * Vector3::z()).z)
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    };
    let summary = StationSummary {
        cameras: rig_se3_projection.len(),
        lasers,
        pupil_radius_mm: Spread::of(rig_se3_projection.iter().map(|p| {
            let at = p * Point3::origin();
            at.x.hypot(at.y) * 1e3
        }))
        .context("no camera")?,
        tilt_deg: Spread::of(rig_se3_projection.iter().map(|p| {
            (p.rotation * Vector3::z())
                .z
                .clamp(-1.0, 1.0)
                .acos()
                .to_degrees()
        }))
        .context("no camera")?,
        focal_change,
        target_height_mm: target_height.map(|h| Spread {
            min: h.min * 1e3,
            mean: h.mean * 1e3,
            max: h.max * 1e3,
        }),
        target_offset_mm: Spread::of(centres.iter().map(|c| c.x.hypot(c.y) * 1e3)),
        target_tilt_deg: Spread::of(rig_se3_target.iter().map(axis_tilt)),
        range_m,
        assembly,
    };
    let item: LibraryItem = serde_json::from_value(serde_json::json!({
        "version": LIBRARY_VERSION,
        "id": options.id,
        "name": options.name,
        "description": format!(
            "The rig of the real run `{}`, as calibrated, in its symmetric frame.",
            source.name()
        ),
        "rig": design,
    }))?;
    item.validate()
        .map_err(|e| anyhow::anyhow!("the rig component: {e}"))?;
    Ok(Station {
        item,
        rig_se3_target,
        target: spec.target,
        summary,
    })
}
