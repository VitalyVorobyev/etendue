//! Radiometry: a laser stripe's chain from optical power to a pixel's electrons, noise and SNR
//! (P22b), the light table and the target's surface optics (P24, P27), the mirror criterion of a
//! covered target over a light (P27), and the radiosity of a matte box (P28).
//!
//! The formulas are the `etendue-radiometry` crate's, the ecosystem's single home for light
//! transport and readout (ADR 0013). They are re-exported here under the paths etendue has always
//! used (`radiometry::signal`, `radiometry::annulus::…`, `radiometry::mirror::fresnel::…`,
//! `radiometry::radiosity::…`), so both name the same items. What stays in this crate is what
//! needs calibration-rs: the mirror criterion's camera ([`mirror::View`], a `CameraModel`), whose
//! pixel rays the crate's criterion takes.
//!
//! `etendue_core::head` applies the stripe's chain at each point of a head's laser plane.
//! Everything is SI: watts, metres, seconds, electrons.

pub mod material;
pub mod mirror;

pub use etendue_radiometry::{
    DEFAULT_REFLECTANCE, LIGHT_SPEED_M_S, PLANCK_J_S, Readout, ReadoutLevel, SensorNoise, Signal,
    curve_at, exposure_for_snr, gaussian_peak_w_per_m2, lambertian_radiance, line_density_w_per_m,
    photon_energy_j, pixel_fraction, pupil_solid_angle_sr, qe_at, readout, saturating_exposure_s,
    signal, signal_for_snr,
};

/// A flat Lambertian annulus (the light table, P24): its radiance from its power, and the
/// irradiance it puts on a surface element parallel to it, or of any orientation with the part
/// below its horizon cut off (`*_at`; `etendue-radiometry`).
pub mod annulus {
    pub use etendue_radiometry::{
        INDIRECT_LED_BAND_HEIGHT_M, INDIRECT_LED_BAND_OFFSET_M, annulus_irradiance,
        annulus_irradiance_at, annulus_irradiance_on_axis, annulus_radiance, disc_irradiance,
        disc_irradiance_at, indirect_annular_led_area, indirect_annular_radiance,
    };
}

/// A Lambertian annulus with soft (raised-cosine) edges (P27, `etendue-radiometry`).
pub mod annulus_taper {
    pub use etendue_radiometry::{
        raised_cosine_ramp, taper_profile, tapered_annulus_area, tapered_annulus_irradiance,
        tapered_annulus_irradiance_at, tapered_annulus_radiance,
    };
}

/// A specular interface's reflection: Fresnel `F0`, and the GGX roughness and BRDF of a lobe
/// (P24, `etendue-radiometry`).
pub mod lobe {
    pub use etendue_radiometry::{
        fresnel_f0, ggx_alpha, ggx_ndf, ggx_reflection, principled_roughness, smith_g1,
    };
}

/// Polarising films, and what a dielectric face reflects between them (`etendue-radiometry`).
pub mod polarization {
    pub use etendue_radiometry::{
        Film, film_diffuse_transmission, film_reflectance, fresnel_reflectance,
        fresnel_reflectance_sp, ggx_film_reflection, reflected_field,
    };
}

/// The radiosity of a matte box lit by strips (P28, `etendue-radiometry`): wall radiance, the
/// irradiance of a surface element inside, what a ray sees.
pub mod radiosity {
    pub use etendue_radiometry::{
        BoxCavity, BoxFace as Face, BoxIrradiance as Irradiance, BoxPatch as Patch,
        BoxSeen as Seen, RADIOSITY_TOLERANCE as TOLERANCE, Radiosity, RectEmitter,
    };

    /// Solve the box `cavity` lit by `emitters` (in its frame), each axis cut into `divisions`
    /// patches (`[x, y, z]`): `etendue_radiometry::solve_radiosity`, with its error as this
    /// crate's.
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a size that is not positive and finite, a reflectance
    /// outside `[0, 1)`, a zero division, or an emitter without a positive size and a finite
    /// radiance `≥ 0`.
    pub fn solve(
        cavity: &BoxCavity,
        emitters: &[RectEmitter],
        divisions: [usize; 3],
    ) -> crate::Result<Radiosity> {
        Ok(etendue_radiometry::solve_radiosity(
            cavity, emitters, divisions,
        )?)
    }
}
