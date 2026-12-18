//! The glare criterion over a baked scenario: every camera at every capture, on every planar
//! target, under every light the criterion takes; then the scenario's shares of views passing
//! each tier, its worst view, and per camera the inner radius a dark field would need.

use std::collections::BTreeMap;

use etendue_core::radiometry::mirror::{Criteria, Glare, Options};
use etendue_scene::{BakedScenario, SceneSpec};
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraModel;

use super::{emitter, pattern, view};
use crate::{Error, Result};

/// One camera at one capture, on one target under one light.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlareRow {
    /// The capture's id.
    pub capture: String,
    /// The baked sample it is at.
    pub sample: usize,
    /// Camera id.
    pub camera: String,
    /// Target id.
    pub target: String,
    /// Light id.
    pub light: String,
    /// The target frame's origin's height above the light's plane, metres.
    pub target_height_m: f64,
    /// The criterion (polygons and grid left out unless asked for).
    #[serde(flatten)]
    pub glare: Glare,
}

/// The shares of views passing each tier.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct TierShares {
    /// Tier 1.
    pub dark_field: f64,
    /// Tier 2.
    pub edge_free: f64,
    /// Tier 3.
    pub contrast: f64,
}

/// The view of the lowest contrast.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worst {
    /// Capture id.
    pub capture: String,
    /// Its baked sample.
    pub sample: usize,
    /// Camera id.
    pub camera: String,
    /// Its lowest contrast with the veil.
    pub contrast_min: f64,
    /// Its overlap fraction.
    pub overlap_fraction: f64,
}

/// One camera over the scenario.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CameraSummary {
    /// Views that see a pattern.
    pub views: usize,
    /// Their shares passing each tier.
    pub pass: TierShares,
    /// The lowest contrast with the veil over them.
    pub contrast_min: Option<f64>,
    /// The inner radius an annulus would need for none of them to mirror it: the farthest any
    /// footprint reaches from its axis, metres.
    pub dark_field_inner_radius_m: Option<f64>,
}

/// The scenario's summary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Views (camera × capture × target × light) that see a pattern.
    pub views: usize,
    /// Their shares passing each tier.
    pub pass: TierShares,
    /// The median of the views' lowest contrasts.
    pub contrast_min_median: Option<f64>,
    /// The view of the lowest contrast.
    pub worst: Option<Worst>,
    /// Per camera.
    pub cameras: BTreeMap<String, CameraSummary>,
}

/// The criterion over a scenario.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlareReport {
    /// The thresholds used.
    pub criteria: Criteria,
    /// What it is and is not.
    pub note: String,
    /// The summary.
    pub summary: Summary,
    /// Every view.
    pub rows: Vec<GlareRow>,
}

/// What every report says of itself.
pub const NOTE: &str = "geometric criterion; clear cover; ignores inter-reflections and lens flare";

/// What a report of a scene with an enclosure adds: the criterion takes each flat light alone, in
/// the open.
pub const ENCLOSURE_NOTE: &str = "the enclosure is not judged: the light its walls return to the \
     target and the veil they mirror in the cover are left out (see radiometry::radiosity)";

/// The note of a report on `scene`: [`NOTE`], and [`ENCLOSURE_NOTE`] when it has an enclosure.
#[must_use]
pub fn note(scene: &SceneSpec) -> String {
    if scene.enclosures.is_empty() {
        NOTE.to_owned()
    } else {
        format!("{NOTE}; {ENCLOSURE_NOTE}")
    }
}

fn shares(rows: &[&GlareRow]) -> TierShares {
    let n = rows.len().max(1) as f64;
    let count = |f: fn(&GlareRow) -> bool| rows.iter().filter(|r| f(r)).count() as f64 / n;
    TierShares {
        dark_field: count(|r| r.glare.tiers.dark_field),
        edge_free: count(|r| r.glare.tiers.edge_free),
        contrast: count(|r| r.glare.tiers.contrast),
    }
}

/// [`GlareReport`]'s summary of `rows` (those that see a pattern count).
#[must_use]
pub fn summarise(rows: &[GlareRow]) -> Summary {
    let seen: Vec<&GlareRow> = rows
        .iter()
        .filter(|r| r.glare.visible_area_m2 > 0.0)
        .collect();
    let worst = seen
        .iter()
        .filter_map(|r| r.glare.contrast_min.map(|c| (c, r)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(c, r)| Worst {
            capture: r.capture.clone(),
            sample: r.sample,
            camera: r.camera.clone(),
            contrast_min: c,
            overlap_fraction: r.glare.overlap_fraction,
        });
    let mut mins: Vec<f64> = seen.iter().filter_map(|r| r.glare.contrast_min).collect();
    mins.sort_by(f64::total_cmp);
    let mut cameras = BTreeMap::new();
    for r in &seen {
        cameras
            .entry(r.camera.clone())
            .or_insert_with(Vec::new)
            .push(*r);
    }
    let cameras = cameras
        .into_iter()
        .map(|(id, rows)| {
            let summary = CameraSummary {
                views: rows.len(),
                pass: shares(&rows),
                contrast_min: rows
                    .iter()
                    .filter_map(|r| r.glare.contrast_min)
                    .min_by(f64::total_cmp),
                dark_field_inner_radius_m: rows
                    .iter()
                    .filter_map(|r| r.glare.radius_range_m.map(|[_, far]| far))
                    .max_by(f64::total_cmp),
            };
            (id, summary)
        })
        .collect();
    Summary {
        views: seen.len(),
        pass: shares(&seen),
        contrast_min_median: (!mins.is_empty()).then(|| mins[mins.len() / 2]),
        worst,
        cameras,
    }
}

/// The criterion for every camera at every capture of `baked` (`scene` in projection frames,
/// `models` its cameras' built models). With `polygons`, each row keeps its footprint and overlap
/// polygons.
///
/// # Errors
///
/// [`Error::InvalidInput`] when a frame the scene names is missing from the bake.
pub fn scenario(
    scene: &SceneSpec,
    models: &[CameraModel],
    baked: &BakedScenario,
    options: &Options,
    polygons: bool,
) -> Result<GlareReport> {
    let frame = |name: &str| {
        baked
            .frames
            .iter()
            .position(|f| f == name)
            .ok_or_else(|| Error::InvalidInput(format!("frame `{name}` is not in the bake")))
    };
    let mut rows = Vec::new();
    for k in baked.capture_indices() {
        let sample = &baked.samples[k];
        let capture = sample
            .capture
            .as_ref()
            .map_or(String::new(), |c| c.id.clone());
        let pose = |name: &str| frame(name).map(|i| sample.world_se3_frame[i]);
        for light in &scene.lights {
            let world_se3_light = pose(&light.id)?;
            if emitter(light, world_se3_light).is_none() {
                continue;
            }
            for target in &scene.targets {
                let world_se3_target = pose(&target.id)?;
                if pattern(&target.geometry, world_se3_target).is_none() {
                    continue;
                }
                let up = world_se3_light.rotation * nalgebra::Vector3::z();
                let target_height_m = (world_se3_target.translation.vector
                    - world_se3_light.translation.vector)
                    .dot(&up);
                for camera in &scene.cameras {
                    let mut glare = view(
                        scene,
                        models,
                        (&camera.id, pose(&camera.id)?),
                        (&target.id, world_se3_target),
                        (&light.id, world_se3_light),
                        options,
                    )?;
                    if !polygons {
                        glare.footprint.clear();
                        glare.overlap.clear();
                    }
                    rows.push(GlareRow {
                        capture: capture.clone(),
                        sample: k,
                        camera: camera.id.clone(),
                        target: target.id.clone(),
                        light: light.id.clone(),
                        target_height_m,
                        glare,
                    });
                }
            }
        }
    }
    Ok(GlareReport {
        criteria: options.criteria,
        note: note(scene),
        summary: summarise(&rows),
        rows,
    })
}
