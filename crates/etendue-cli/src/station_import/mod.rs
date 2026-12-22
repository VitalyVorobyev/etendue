//! `etendue station import` (P27 step 3): calib-light's station document as what etendue renders
//! with: the light as scene lights, and one photometric document per rig.
//!
//! - **The light.** A flat table (a revolved emitter with a level meridian written inside-out,
//!   which emits along +Z) becomes a [`LightShape::Annulus`] at its height in the station frame,
//!   its raised-cosine ramps the annulus's `edge_taper`, its power `π L · A_eff` from
//!   `etendue_core::radiometry::annulus_taper` (the document's own total is compared and
//!   reported). Anything else in the document (a wall, a cone, a ring of LEDs, crossed
//!   polarisers) has no scene light and is refused, so a station is never imported in part.
//! - **The sensor.** The design's own numbers for each rig's cameras, with their provenance
//!   carried into the report: where the design assumed, the import says so. A rig whose cameras
//!   differ in any of them is refused. A rig given a measured readout (`--sensor <rig>=<file>`,
//!   [`measured`]) takes its gain, read noise, black level and bit depth instead, with the
//!   exposures scaled so the design's levels stay.
//! - **The exposure.** The rig's `target` frame is the document's fixed exposure; its `laser`
//!   frame, when it has one, the document's `laser_frame`.
//! - **The levels.** The document's predicted electrons per pose and camera are written out
//!   with the target's pose in etendue's target frame (the document's has +Y print-down and
//!   the front face along −Z; etendue's faces +Z with print-down along −Y: a half turn about X).
//!
//! The station frame is the rig's symmetric frame at the centroid of its entrance pupils, +Z
//! along the mean optical axis, camera 0 towards +X; a scene places the lights with it.

pub mod document;
pub mod measured;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use etendue_core::radiometry::annulus_taper::tapered_annulus_area;
use etendue_scene::{AnnulusTaper, FrameRef, LightShape, LightSpec, SensorPart, WORLD};
use etendue_synth::photometry::{Exposure, LaserFrame, Photometric};
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};
use serde::Serialize;

use self::document::{Camera, Emitter, Sourced, StationDocument};
use self::measured::{MeasuredReport, MeasuredSensor};
use crate::load::read_json;
use crate::render::photometric::{PhotometricDocument, SensorSource};

/// The station document version the import reads.
pub const STATION_VERSION: u32 = 1;

/// What [`import`] wrote.
#[derive(Clone, Debug, Serialize)]
pub struct ImportReport {
    /// The station's id.
    pub station: String,
    /// `lights.json`: the scene lights, in the station frame.
    pub lights: PathBuf,
    /// The power the lights emit, watts, and the document's own total.
    pub power_w: f64,
    /// The document's `power.emitted_flux_w`.
    pub document_power_w: f64,
    /// Per rig.
    pub rigs: Vec<RigReport>,
    /// `levels.json`, when the document predicts levels.
    pub levels: Option<PathBuf>,
    /// The document's assumptions, verbatim.
    pub assumptions: Vec<String>,
}

/// One rig of an [`ImportReport`].
#[derive(Clone, Debug, Serialize)]
pub struct RigReport {
    /// The rig's id.
    pub rig: String,
    /// `photometric_<rig>.json`.
    pub photometric: PathBuf,
    /// The f-number the design's levels are for.
    pub f_number: f64,
    /// Where each sensor and lens number comes from, in the document's words
    /// (`datasheet`, `assumed`, …; `unstated` when it gives none).
    pub provenance: Vec<(String, String)>,
    /// The measured readout that replaced the design's, if one was given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub measured: Option<MeasuredReport>,
}

/// One camera's predicted levels at one pose, in etendue's conventions.
#[derive(Clone, Debug, Serialize)]
pub struct Level {
    /// The pose's id.
    pub pose_id: String,
    /// The rig's id.
    pub rig: String,
    /// The camera's id in the document.
    pub camera: String,
    /// The target in the station frame, etendue's target frame (facing +Z, print-down −Y).
    pub station_se3_target: Isometry3<f64>,
    /// The exposure the electrons are for, seconds.
    pub exposure_s: f64,
    /// The probed points.
    pub probes: Vec<LevelProbe>,
}

/// A probed point of a [`Level`].
#[derive(Clone, Copy, Debug, Serialize)]
pub struct LevelProbe {
    /// The point in etendue's target frame, metres.
    pub target_xy_m: [f64; 2],
    /// Irradiance on the target there, W/m².
    pub irradiance_w_m2: f64,
    /// Electrons of white ink's diffuse signal.
    pub white_e: f64,
    /// Electrons of black ink's diffuse signal.
    pub black_e: f64,
    /// Electrons of the station's mirror image in the cover, added to both.
    pub specular_e: f64,
}

/// The scene lights of `doc`'s station, in the station frame.
///
/// # Errors
///
/// If the station has anything but flat tables emitting upwards.
pub fn lights(doc: &StationDocument) -> Result<Vec<LightSpec>> {
    let station = &doc.station;
    if station.polarizers.is_some() {
        bail!(
            "station `{}` has polarisers: no scene light carries one",
            station.id
        );
    }
    station
        .emitters
        .iter()
        .map(|e| {
            let Emitter::Revolved {
                id,
                start_rz_m: [r0, z0],
                end_rz_m: [r1, z1],
                radiance_w_m2_sr,
                edge_taper_m: [w0, w1],
            } = e
            else {
                bail!(
                    "station `{}` has an emitter that is not a surface of revolution: only a \
                     flat table is a scene light",
                    station.id
                );
            };
            if (z1 - z0).abs() > 1e-9 || r1 <= r0 {
                bail!(
                    "emitter `{id}` is not a flat table emitting upwards (its meridian runs from \
                     [{r0}, {z0}] to [{r1}, {z1}]): only that is a scene light"
                );
            }
            if w0 + w1 > r1 - r0 {
                bail!("emitter `{id}`: its ramps overlap, which an annulus's edge taper does not");
            }
            let taper = [*w0, *w1];
            let power_w = std::f64::consts::PI
                * radiance_w_m2_sr
                * station.drive
                * tapered_annulus_area(*r0, *r1, taper);
            Ok(LightSpec {
                film: None,
                id: id.clone(),
                parent: FrameRef::from(WORLD),
                parent_se3_self: Isometry3::translation(0.0, 0.0, *z0),
                power_w,
                color: [1.0; 3],
                shape: LightShape::Annulus {
                    inner_radius_m: *r0,
                    outer_radius_m: *r1,
                    edge_taper: (w0 + w1 > 0.0).then_some(AnnulusTaper {
                        inner_width_m: *w0,
                        outer_width_m: *w1,
                    }),
                },
            })
        })
        .collect()
}

/// A curve at `nm`, linear between its points and held beyond its ends.
fn at(points: &[[f64; 2]], nm: f64) -> Option<f64> {
    let (first, last) = (points.first()?, points.last()?);
    if nm <= first[0] {
        return Some(first[1]);
    }
    if nm >= last[0] {
        return Some(last[1]);
    }
    points
        .windows(2)
        .find(|w| nm <= w[1][0])
        .map(|w| w[0][1] + (w[1][1] - w[0][1]) * (nm - w[0][0]) / (w[1][0] - w[0][0]))
}

/// A rig's photometric document as [`photometric`] derives it.
#[derive(Clone, Debug)]
pub struct RigPhotometric {
    /// The document `etendue render --photometric` reads.
    pub document: PhotometricDocument,
    /// The f-number the design's levels are for.
    pub f_number: f64,
    /// Where each number comes from ([`RigReport::provenance`]).
    pub provenance: Vec<(String, String)>,
}

/// The photometric document of rig `rig_id` of `doc`, the f-number its levels are for, and
/// where its numbers come from.
///
/// # Errors
///
/// If the rig is not in the document, has no `target` exposure, or its cameras differ in what
/// the document takes for the sensor and the lens.
pub fn photometric(doc: &StationDocument, rig_id: &str) -> Result<RigPhotometric> {
    let rig = doc
        .rigs
        .iter()
        .find(|r| r.id == rig_id)
        .with_context(|| format!("the station document has no rig `{rig_id}`"))?;
    let [first, rest @ ..] = rig.rig.cameras.as_slice() else {
        bail!("rig `{rig_id}` has no camera");
    };
    let key = |c: &Camera| {
        (
            [c.width_px, c.height_px, c.bit_depth],
            [
                c.pixel_pitch_um.value,
                c.f_number.value,
                c.full_well_e.value,
                c.read_noise_e.value,
                c.dark_current_e_s.value,
                c.gain_dn_per_e.value,
                c.black_level_dn,
            ],
            c.qe.value.points.clone(),
            c.lens_transmission.value.points.clone(),
        )
    };
    if let Some(other) = rest.iter().find(|c| key(c) != key(first)) {
        bail!(
            "rig `{rig_id}`: cameras `{}` and `{}` differ in sensor or lens; one photometric \
             document describes one sensor",
            first.id,
            other.id
        );
    }
    let nm = doc.station.wavelength_nm;
    let exposure = |frame: &str| {
        doc.exposures
            .iter()
            .find(|e| e.rig == rig_id && e.frame == frame)
    };
    let target = exposure("target")
        .with_context(|| format!("rig `{rig_id}` has no `target` exposure in the document"))?;
    // The target frame's gain scales the conversion gain; the laser frame's is relative to it.
    let gain_dn_per_electron = first.gain_dn_per_e.value * target.gain;
    let lens_transmission = at(&first.lens_transmission.value.points, nm)
        .with_context(|| format!("rig `{rig_id}`: an empty lens transmission curve"))?;
    let document = Photometric {
        sensor: SensorSource::Part(SensorPart {
            pixel_pitch_m: first.pixel_pitch_um.value * 1e-6,
            resolution: [first.width_px, first.height_px],
            well_depth_e: Some(first.full_well_e.value),
            read_noise_e: Some(first.read_noise_e.value),
            peak_qe: None,
            qe_curve: Some(first.qe.value.points.clone()),
            dark_current_e_per_s: Some(first.dark_current_e_s.value),
        }),
        wavelength_nm: nm,
        lens_transmission,
        exposure: Exposure::Fixed {
            exposure_s: target.exposure_ms * 1e-3,
        },
        bits: Some(first.bit_depth),
        gain_dn_per_electron: Some(gain_dn_per_electron),
        black_level_dn: first.black_level_dn,
        prnu: 0.0,
        rgb_weights: [0.2126, 0.7152, 0.0722],
        seed: 0,
        noiseless: false,
        optics: Default::default(),
        blur: Default::default(),
        laser_frame: exposure("laser").map(|l| LaserFrame {
            exposure_s: l.exposure_ms * 1e-3,
            gain: l.gain / target.gain,
        }),
    };
    fn source<T>(name: &str, s: &Sourced<T>) -> (String, String) {
        let provenance = s.provenance.as_deref().unwrap_or("unstated");
        let text = match &s.note {
            Some(note) => format!("{provenance}: {note}"),
            None => provenance.to_owned(),
        };
        (name.to_owned(), text)
    }
    let provenance = vec![
        source("pixel_pitch", &first.pixel_pitch_um),
        source("full_well", &first.full_well_e),
        source("read_noise", &first.read_noise_e),
        source("dark_current", &first.dark_current_e_s),
        source("qe", &first.qe),
        source("conversion_gain", &first.gain_dn_per_e),
        source("lens_transmission", &first.lens_transmission),
        source("f_number", &first.f_number),
    ];
    Ok(RigPhotometric {
        document,
        f_number: first.f_number.value,
        provenance,
    })
}

/// The document's predicted levels in etendue's conventions.
#[must_use]
pub fn levels(doc: &StationDocument) -> Vec<Level> {
    // The document's target frame to etendue's: a half turn about X (y and z change sign).
    let flip = Isometry3::from_parts(
        Translation3::identity(),
        UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI),
    );
    doc.pose_levels
        .iter()
        .map(|p| Level {
            pose_id: p.pose_id.clone(),
            rig: p.rig.clone(),
            camera: p.camera.clone(),
            station_se3_target: p.station_se3_target * flip,
            exposure_s: p.exposure_ms * 1e-3,
            probes: p
                .probes
                .iter()
                .map(|q| LevelProbe {
                    target_xy_m: [q.target_xy_m[0], -q.target_xy_m[1]],
                    irradiance_w_m2: q.radiance.irradiance_w_m2,
                    white_e: q.white_e,
                    black_e: q.black_e,
                    specular_e: q.specular_e,
                })
                .collect(),
        })
        .collect()
}

fn write<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    std::fs::write(path, serde_json::to_string_pretty(value)? + "\n")
        .with_context(|| format!("writing {}", path.display()))
}

/// Import the station document at `path` into `out`: `lights.json`, `photometric_<rig>.json`
/// per rig, `levels.json` and `import_report.json`. `sensors` names, by rig, a file of its
/// measured readout ([`measured`]).
///
/// # Errors
///
/// If the document does not read, is of another version, or holds what etendue cannot render
/// (module docs); if a sensor file does not read or names a rig the document does not have; if a
/// file cannot be written.
pub fn import(
    path: &Path,
    out: &Path,
    sensors: &BTreeMap<String, PathBuf>,
) -> Result<ImportReport> {
    let doc: StationDocument = read_json(path, "station document")?;
    if doc.version != STATION_VERSION {
        bail!(
            "{}: station document version {}; this etendue reads version {STATION_VERSION}",
            path.display(),
            doc.version
        );
    }
    if let Some(rig) = sensors
        .keys()
        .find(|r| !doc.rigs.iter().any(|g| &g.id == *r))
    {
        bail!("a measured sensor for rig `{rig}`, which the station document does not have");
    }
    let lights = lights(&doc)?;
    std::fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    let lights_path = out.join("lights.json");
    write(&lights_path, &lights)?;
    let mut rigs = Vec::new();
    for rig in &doc.rigs {
        let RigPhotometric {
            mut document,
            f_number,
            mut provenance,
        } = photometric(&doc, &rig.id)?;
        let measured = match sensors.get(&rig.id) {
            Some(file) => {
                let sensor: MeasuredSensor = read_json(file, "measured sensor")?;
                let exposure_factor = measured::apply(&mut document, &sensor, file)
                    .with_context(|| format!("rig `{}`: {}", rig.id, file.display()))?;
                let text = format!(
                    "measured: {}",
                    sensor
                        .note
                        .as_deref()
                        .unwrap_or(&file.display().to_string())
                );
                for (name, source) in &mut provenance {
                    if matches!(name.as_str(), "read_noise" | "conversion_gain") {
                        source.clone_from(&text);
                    }
                }
                Some(MeasuredReport {
                    file: file.clone(),
                    sensor,
                    exposure_factor,
                })
            }
            None => None,
        };
        let file = out.join(format!("photometric_{}.json", rig.id));
        write(&file, &document)?;
        rigs.push(RigReport {
            rig: rig.id.clone(),
            photometric: file,
            f_number,
            provenance,
            measured,
        });
    }
    let predicted = levels(&doc);
    let levels_path = if predicted.is_empty() {
        None
    } else {
        let file = out.join("levels.json");
        write(&file, &predicted)?;
        Some(file)
    };
    let report = ImportReport {
        station: doc.station.id.clone(),
        lights: lights_path,
        power_w: lights.iter().map(|l| l.power_w).sum(),
        document_power_w: doc.power.emitted_flux_w,
        rigs,
        levels: levels_path,
        assumptions: doc.assumptions.clone(),
    };
    write(&out.join("import_report.json"), &report)?;
    Ok(report)
}

#[cfg(test)]
mod tests;
