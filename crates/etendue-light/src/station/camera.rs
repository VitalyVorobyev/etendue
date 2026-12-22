//! A camera as the predictor takes it: calibration-rs's projection, the camera equation of its
//! physical optics, the measured sensor, and the lens that blurs it.

use etendue_core::from_scene::camera_optics;
use etendue_core::optics::{CameraOptics, PhysicalCamera};
use etendue_core::radiometry::Readout;
use etendue_scene::{CameraSpec, OpticsSpec};
use etendue_synth::photometry::{CameraPhotometry, Photometric};
use nalgebra::Point3;
use vision_calibration_core::CameraModel;

use crate::error::{Error, Result};
use crate::view::blur_settings;

/// The blur σ of a pixel alone, px: a uniform square's.
const PIXEL_SIGMA_PX: f64 = 0.288_675_134_594_812_9;

/// The blur σ taken where the lens gives none (a point it cannot focus), px.
const LOST_SIGMA_PX: f64 = 4.0;

/// A camera of a [`super::Station`].
#[derive(Debug, Clone)]
pub struct StationCamera {
    /// Its id in the scene.
    pub id: String,
    resolution: [u32; 2],
    model: CameraModel,
    photometry: CameraPhotometry,
    readout: Readout,
    /// The lens that blurs it and its floor σ; none: a sharp image.
    blur: Option<(CameraOptics, f64)>,
    wavelength_m: f64,
}

impl StationCamera {
    /// `camera` (in its projection frame) with `optics`, behind the sensor of `settings`.
    pub(super) fn new(
        camera: &CameraSpec,
        optics: &OpticsSpec,
        settings: &Photometric,
    ) -> Result<Self> {
        let bad = |e: String| Error::Unsupported(format!("camera `{}`: {e}", camera.id));
        let photometry = CameraPhotometry::new(settings, optics, &camera.params)
            .map_err(|e| bad(e.to_string()))?;
        let model = camera.params.build().map_err(|e| bad(e.to_string()))?;
        let blur = settings
            .blur
            .get(&camera.id)
            .map(|b| {
                let spec = b
                    .optics_for(&camera.id, Some(optics))
                    .map_err(|e| bad(e.to_string()))?;
                let principal = photometry.camera().optics().principal_point();
                let lens = camera_optics(spec, principal).map_err(|e| bad(e.to_string()))?;
                Ok((lens, b.floor_sigma_px))
            })
            .transpose()?;
        // The gain, bits and black level the renders use.
        let sensor = photometry.sensor_model(1.0);
        Ok(Self {
            id: camera.id.clone(),
            resolution: camera.resolution,
            model,
            readout: Readout::new(
                sensor.gain_dn_per_electron,
                sensor.black_level_dn,
                sensor.bits,
                sensor.full_well_electrons,
                sensor.read_noise_electrons,
                sensor.dark_electrons,
            ),
            photometry,
            blur,
            wavelength_m: settings.wavelength_nm * 1e-9,
        })
    }

    /// Whether its images are blurred by its lens (its photometric document says so).
    #[must_use]
    pub fn is_blurred(&self) -> bool {
        self.blur.is_some()
    }

    pub(crate) fn physical(&self) -> &PhysicalCamera {
        self.photometry.camera()
    }

    pub(crate) fn optics(&self) -> &CameraOptics {
        self.physical().optics()
    }

    pub(crate) fn readout(&self) -> Readout {
        self.readout
    }

    pub(crate) fn electrons_per_radiance_s(&self) -> f64 {
        self.photometry.electrons_per_radiance_s()
    }

    /// The exposure for a run whose brightest pixel collects `brightest`, W/(m²·sr), seconds.
    pub(crate) fn exposure_s(&self, brightest: f64) -> f64 {
        self.photometry.exposure(Some(brightest)).exposure_s
    }

    /// The pixel of a point of its projection frame.
    pub(crate) fn project(&self, p: &Point3<f64>) -> Option<[f64; 2]> {
        if p.z <= 1e-6 {
            return None;
        }
        self.model.project_point(p).map(|px| [px.x, px.y])
    }

    /// Whether `px` is in the image.
    pub(crate) fn sees(&self, px: &[f64; 2]) -> bool {
        let [w, h] = self.resolution.map(f64::from);
        (-0.5..=w - 0.5).contains(&px[0]) && (-0.5..=h - 0.5).contains(&px[1])
    }

    /// Whether `px` is at least `margin` pixels inside the image.
    pub(crate) fn sees_within(&self, px: &[f64; 2], margin: f64) -> bool {
        let [w, h] = self.resolution.map(f64::from);
        (margin..=w - 1.0 - margin).contains(&px[0]) && (margin..=h - 1.0 - margin).contains(&px[1])
    }

    /// The blur σ of a point of its projection frame, px, the pixel included.
    pub(crate) fn blur_px(&self, p: &Point3<f64>) -> f64 {
        let Some((lens, floor)) = &self.blur else {
            return PIXEL_SIGMA_PX;
        };
        lens.blur_budget(
            &(lens.mech_se3_projection() * p),
            &blur_settings(self.wavelength_m, *floor),
        )
        .map_or(LOST_SIGMA_PX, |b| b.sigma_px())
    }
}
