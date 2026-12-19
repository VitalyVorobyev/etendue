//! The cell's blur (cell version 2, P25b): the optics that blur each replayed camera's images.
//!
//! A replayed camera projects with its calibrated model; the blur takes from the cell what the
//! calibration does not give: the lens's pupil magnification, where it is focused and from which
//! reference, its f-number (the cell's `optics.f_number` unless set here), and the camera's blur
//! floor. `etendue-core`'s `blur_optics` turns them into optics with the calibration's scale and
//! (physical) tilt.

use std::collections::BTreeMap;

use anyhow::{Context, Result, ensure};
use etendue_core::optics::{DEFAULT_DETECTOR_RATIO, FocusReference, blur_optics};
use etendue_synth::blur::gaussian_sigma_px;
use etendue_synth::photometry::CameraBlur;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraParams;

use super::ReplayBlur;

/// The default supersampling of a blurred replay: the canonical render's pixels per camera pixel
/// (and the operator's sub-pixels per side). 4, the lowest at which G25.2's record measures the
/// blur within the gate's 0.5 % of the contrast from the exact image (0.31 % over σ 0.5–4 px; 1.1 %
/// at 2, 6 % at 1), at about 1.6 s per 720×540 image.
pub const DEFAULT_BLUR_SUPERSAMPLE: u32 = 4;

/// How the cell blurs its images (`blur`, cell version 2). Absent: sharp images.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellBlur {
    /// Blur the images (true by default). False keeps the section and renders sharp images, as a
    /// cell without one does.
    #[serde(default = "yes")]
    pub enabled: bool,
    /// The lens's pupil magnification `m_p`, exit over entrance pupil (1 by default).
    #[serde(default = "unit")]
    pub pupil_magnification: f64,
    /// Where the lens is focused. By default `optics.focus_distance_m` from the image plane, or
    /// its default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<CellFocus>,
    /// The f-number of the blur (by default `optics.f_number`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f_number: Option<f64>,
    /// The cameras' blur floor beyond defocus and diffraction, σ in pixels (0 by default).
    #[serde(default)]
    pub floor_sigma_px: f64,
    /// The ratio of a detector's blur σ to the model's second-moment σ (`k_d`, gate G25.3; 1 by
    /// default). The render does not use it: it relates the σ calibration-rs measures on the
    /// images to the model's.
    #[serde(default = "ratio")]
    pub detector_ratio: f64,
    /// Canonical pixels per camera pixel, and the blur's sub-pixels per side
    /// ([`DEFAULT_BLUR_SUPERSAMPLE`] by default).
    #[serde(default = "supersample")]
    pub supersample: u32,
    /// How far beyond the frame the render reaches for the light the blur brings into it, px.
    /// Given, it binds: an image whose blur reaches farther is refused. Absent, the default
    /// (32 px), or the blur's farthest reach over the views when that is more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub margin_px: Option<u32>,
    /// Per-camera values, by camera id, over the ones above.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub cameras: BTreeMap<String, CameraBlurOverride>,
}

fn yes() -> bool {
    true
}

fn unit() -> f64 {
    1.0
}

fn ratio() -> f64 {
    DEFAULT_DETECTOR_RATIO
}

fn supersample() -> u32 {
    DEFAULT_BLUR_SUPERSAMPLE
}

/// One camera's blur values over the cell's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CameraBlurOverride {
    /// The lens's pupil magnification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pupil_magnification: Option<f64>,
    /// Where the lens is focused.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus: Option<CellFocus>,
    /// The f-number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub f_number: Option<f64>,
    /// The blur floor, σ in pixels.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub floor_sigma_px: Option<f64>,
    /// The detector's σ per model σ.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detector_ratio: Option<f64>,
    /// How far the physical sensor tilt is turned about the optical axis from where the
    /// calibrated tilt puts it, degrees ([`turn`]): the plane of best focus turned with it, the
    /// projection unchanged. `etendue real blur` fits it; a camera's own only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilt_azimuth_deg: Option<f64>,
}

/// A sensor tilt `[about x, about y]` (rad) turned by `azimuth_rad` about the optical axis: the
/// same tilt about an axis turned that much in the sensor's plane. First-order only: it rotates
/// the pair of small angles as a vector, exact for a tilt about a single axis and in error by
/// terms of the order of the product of the two angles (about 1e-3 of the tilt for these
/// cameras' few degrees) for a compound one.
#[must_use]
pub fn turn(tilt: [f64; 2], azimuth_rad: f64) -> [f64; 2] {
    let (s, c) = azimuth_rad.sin_cos();
    [c * tilt[0] - s * tilt[1], s * tilt[0] + c * tilt[1]]
}

/// A focus setting: the distance to the in-focus point on the axis, from a reference.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CellFocus {
    /// Distance, metres.
    pub distance_m: f64,
    /// What it is measured from (`datum` by default: the image plane).
    #[serde(default)]
    pub reference: FocusFrom,
}

/// What a focus distance is measured from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FocusFrom {
    /// The image-plane datum (the camera's mechanical frame).
    #[default]
    Datum,
    /// The lens's front principal plane: a thin-lens focus scale.
    FrontPrincipalPlane,
    /// The entrance pupil: the centre of projection, where a calibration's camera sits.
    EntrancePupil,
}

impl From<FocusFrom> for FocusReference {
    fn from(f: FocusFrom) -> Self {
        match f {
            FocusFrom::Datum => Self::Datum,
            FocusFrom::FrontPrincipalPlane => Self::FrontPrincipalPlane,
            FocusFrom::EntrancePupil => Self::EntrancePupil,
        }
    }
}

/// One camera's blur as the cell sets it.
#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedBlur {
    /// The render's blur.
    pub blur: CameraBlur,
    /// The detector's σ per model σ.
    pub detector_ratio: f64,
}

impl CellBlur {
    /// Check the values.
    ///
    /// # Errors
    ///
    /// For a non-positive pupil magnification, f-number, focus distance, ratio or supersampling,
    /// or a negative floor.
    pub fn check(&self) -> Result<()> {
        let all = std::iter::once((None, self.as_override())).chain(
            self.cameras
                .iter()
                .map(|(id, o)| (Some(id.as_str()), o.clone())),
        );
        for (id, o) in all {
            let at = id.map_or_else(|| "blur".to_owned(), |id| format!("blur.cameras.{id}"));
            for (name, v) in [
                ("pupil_magnification", o.pupil_magnification),
                ("f_number", o.f_number),
                ("focus.distance_m", o.focus.map(|f| f.distance_m)),
                ("detector_ratio", o.detector_ratio),
            ] {
                if let Some(v) = v {
                    ensure!(v.is_finite() && v > 0.0, "{at}.{name} must be > 0, got {v}");
                }
            }
            if let Some(v) = o.tilt_azimuth_deg {
                ensure!(
                    id.is_some() && v.is_finite() && v.abs() <= 180.0,
                    "{at}.tilt_azimuth_deg must be a camera's, in −180 … 180°, got {v}"
                );
            }
            if let Some(v) = o.floor_sigma_px {
                ensure!(
                    v.is_finite() && v >= 0.0,
                    "{at}.floor_sigma_px must be ≥ 0, got {v}"
                );
            }
        }
        ensure!(
            (1..=8).contains(&self.supersample),
            "blur.supersample must be in 1 … 8, got {}",
            self.supersample
        );
        Ok(())
    }

    fn as_override(&self) -> CameraBlurOverride {
        CameraBlurOverride {
            pupil_magnification: Some(self.pupil_magnification),
            focus: self.focus,
            f_number: self.f_number,
            floor_sigma_px: Some(self.floor_sigma_px),
            detector_ratio: Some(self.detector_ratio),
            tilt_azimuth_deg: None,
        }
    }

    /// Each camera's blur: `cameras` with their calibrated models, behind pixels of
    /// `pixel_pitch_m`, at the cell's `f_number` and default focus `focus_m` (from the datum)
    /// where the section sets none.
    ///
    /// # Errors
    ///
    /// If the section names a camera that is not replayed, or a camera's optics are invalid.
    pub fn resolve(
        &self,
        cameras: &[(String, CameraParams)],
        pixel_pitch_m: f64,
        f_number: f64,
        focus_m: f64,
    ) -> Result<BTreeMap<String, ResolvedBlur>> {
        for id in self.cameras.keys() {
            ensure!(
                cameras.iter().any(|(c, _)| c == id),
                "blur.cameras names `{id}`, which the run does not have"
            );
        }
        cameras
            .iter()
            .map(|(id, params)| {
                let o = self.cameras.get(id).cloned().unwrap_or_default();
                let m_p = o.pupil_magnification.unwrap_or(self.pupil_magnification);
                let focus = o.focus.or(self.focus).unwrap_or(CellFocus {
                    distance_m: focus_m,
                    reference: FocusFrom::Datum,
                });
                let n = o.f_number.or(self.f_number).unwrap_or(f_number);
                let mut optics = blur_optics(
                    params,
                    pixel_pitch_m,
                    n,
                    m_p,
                    focus.distance_m,
                    focus.reference.into(),
                )
                .with_context(|| format!("camera `{id}`'s blur optics"))?;
                if let Some(a) = o.tilt_azimuth_deg {
                    optics.tilt_rad = turn(optics.tilt_rad, a.to_radians());
                }
                Ok((
                    id.clone(),
                    ResolvedBlur {
                        blur: CameraBlur {
                            optics: Some(optics),
                            floor_sigma_px: o.floor_sigma_px.unwrap_or(self.floor_sigma_px),
                            margin_px: self.margin_px,
                        },
                        detector_ratio: o.detector_ratio.unwrap_or(self.detector_ratio),
                    },
                ))
            })
            .collect()
    }
}

/// A camera's blur for the report: its optics, its Gaussian σ at `wavelength_nm`, its floor and
/// ratio.
pub(super) fn replay_blur(
    resolved: &ResolvedBlur,
    params: &vision_calibration_core::CameraParams,
    wavelength_nm: f64,
) -> Result<ReplayBlur> {
    let blur = &resolved.blur;
    let spec = blur
        .optics
        .as_ref()
        .context("a replayed camera's blur names its optics")?;
    let k = &params.intrinsics;
    let optics = etendue_core::from_scene::camera_optics(spec, [k.cx, k.cy])?;
    Ok(ReplayBlur {
        optics: spec.clone(),
        gaussian_sigma_px: gaussian_sigma_px(&optics, wavelength_nm * 1e-9, blur.floor_sigma_px),
        floor_sigma_px: blur.floor_sigma_px,
        detector_ratio: resolved.detector_ratio,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use vision_calibration_core::{DistortionParams, FxFyCxCy, ProjectionParams, SensorParams};

    fn params() -> CameraParams {
        CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Identity,
            FxFyCxCy {
                fx: 4000.0,
                fy: 4001.0,
                cx: 360.0,
                cy: 270.0,
            },
        )
    }

    #[test]
    fn defaults_overrides_and_refusals() {
        let blur: CellBlur = serde_json::from_value(json!({
            "pupil_magnification": 1.5,
            "floor_sigma_px": 0.3,
            "cameras": {"cam1": {"focus": {"distance_m": 0.4, "reference": "entrance_pupil"},
                                 "f_number": 8}}
        }))
        .unwrap();
        assert!(blur.enabled);
        assert_eq!((blur.detector_ratio, blur.supersample), (1.0, 4));
        blur.check().unwrap();
        let cameras = [("cam0".to_owned(), params()), ("cam1".to_owned(), params())];
        let resolved = blur.resolve(&cameras, 3.45e-6, 5.6, 0.5).unwrap();
        let (a, b) = (&resolved["cam0"].blur, &resolved["cam1"].blur);
        assert_eq!(a.floor_sigma_px, 0.3);
        let (a, b) = (a.optics.as_ref().unwrap(), b.optics.as_ref().unwrap());
        assert_eq!((a.lens.f_number, b.lens.f_number), (5.6, 8.0));
        assert_eq!(a.focus_distance_m, 0.5);
        assert!(b.focus_distance_m > 0.4);
        let unknown = CellBlur {
            cameras: [("cam9".to_owned(), CameraBlurOverride::default())].into(),
            ..blur.clone()
        };
        assert!(unknown.resolve(&cameras, 3.45e-6, 5.6, 0.5).is_err());
        let bad = CellBlur {
            floor_sigma_px: -1.0,
            ..blur
        };
        assert!(bad.check().is_err());
        assert!(
            serde_json::from_value::<CellBlur>(json!({"focus": {"distance_m": 1, "from": "x"}}))
                .is_err()
        );
    }

    #[test]
    fn a_cameras_tilt_azimuth_turns_its_physical_tilt() {
        let mut tilted = params();
        tilted.sensor = SensorParams::Scheimpflug {
            params: vision_calibration_core::ScheimpflugParams {
                tilt_x: 0.05,
                tilt_y: 0.0,
            },
        };
        let cameras = [("cam0".to_owned(), tilted)];
        let blur: CellBlur = serde_json::from_value(json!({
            "pupil_magnification": 2.0,
            "cameras": {"cam0": {"tilt_azimuth_deg": 90}}
        }))
        .unwrap();
        blur.check().unwrap();
        let plain = CellBlur {
            cameras: BTreeMap::new(),
            ..blur.clone()
        };
        let tilt = |b: &CellBlur| {
            b.resolve(&cameras, 3.45e-6, 5.6, 0.5).unwrap()["cam0"]
                .blur
                .optics
                .as_ref()
                .unwrap()
                .tilt_rad
        };
        let (a, b) = (tilt(&plain), tilt(&blur));
        assert!(a[0] > 0.0 && a[1].abs() < 1e-15);
        assert!(
            (b[0]).abs() < 1e-15 && (b[1] - a[0]).abs() < 1e-15,
            "{a:?} → {b:?}"
        );
        assert_eq!(turn([0.3, -0.1], 0.0), [0.3, -0.1]);
        // A camera's own only, and finite.
        let shared: Result<CellBlur, _> = serde_json::from_value(json!({"tilt_azimuth_deg": 3}));
        assert!(shared.is_err());
        let wild: CellBlur =
            serde_json::from_value(json!({"cameras": {"cam0": {"tilt_azimuth_deg": 400}}}))
                .unwrap();
        assert!(wild.check().is_err());
    }
}
