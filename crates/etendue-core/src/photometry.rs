//! The camera equation (P24c): from the radiance of the scene to the irradiance on a
//! [`PhysicalCamera`]'s sensor and the electrons a pixel collects, monochromatic. The formulas in
//! plain numbers are `etendue-radiometry`'s (`sensor_irradiance_per_radiance`,
//! `electrons_per_radiance_s`); this module gives them the camera's geometry.
//!
//! # The geometry
//!
//! The lens is lossless apart from its transmission `T`, so radiance is conserved along a ray.
//! Seen from a point on the sensor, the exit pupil E′ shows the radiance `T·L` of the scene along
//! that pixel's chief ray. A pupil small against its distance gives the irradiance on the sensor
//! as the pupil's solid angle, oblique twice:
//!
//! ```text
//! E(p) = T · L · Ω′(p) · cos θ_s(p),      Ω′(p) = π (D′/2)² · cos θ_p(p) / ρ(p)²
//! ```
//!
//! - `p` is the pixel's point on the sensor ([`CameraOptics::sensor_point`](crate::optics::CameraOptics::sensor_point));
//! - `ρ = |E′ − p|`, the distance from the pixel to the centre of the exit pupil;
//! - `cos θ_p` is the chief ray's obliquity at the pupil: its angle to the lens axis, the pupil's
//!   normal ([`pupil_solid_angle_sr`](crate::radiometry::pupil_solid_angle_sr));
//! - `cos θ_s` is its obliquity at the sensor: its angle to the sensor's normal, which a tilted
//!   (Scheimpflug) sensor turns away from the axis;
//! - `D′ = m_p · f / N`, the exit pupil's diameter.
//!
//! The pixel collects `Φ = E · pitch²` and, over an exposure `t`, `QE · Φ · t / (h·c/λ)`
//! electrons ([`signal`](crate::radiometry::signal)).
//!
//! # On the axis
//!
//! At the principal point `p = S`, `ρ = z_E′` and `cos θ_p = 1`. With `z_E′ = m_p · pitch · f_x`
//! (the derived pinhole) the untilted irradiance is the paraxial camera equation with the working
//! f-number `N_w = N · (1 + m/m_p)` ([`CameraOptics::working_f_number`](crate::optics::CameraOptics::working_f_number)), `m` the
//! magnification at the focus setting:
//!
//! ```text
//! E₀ = T · L · π / (4 N_w²) · cos τ,
//! ```
//!
//! `cos τ = n_z`, the sensor normal's angle to the axis (1 untilted). It equals the P22b chain
//! ([`crate::radiometry`]) for a patch on the axis, which counts the same light in object space:
//! a pixel's footprint `(R/f_x)²` at distance `R` from the entrance pupil, under the entrance
//! pupil's solid angle `π (D/2)² / R²`; `R` cancels (étendue is conserved). The P22b chain takes
//! the footprint from `f_x` alone, so for a tilted sensor it leaves out `cos τ` (and `f_x ≠ f_y`).
//!
//! # Relative illumination
//!
//! [`relative_illumination`] is `E(p) / E(S)`. Untilted, `cos θ_s = cos θ_p = cos θ′` and
//! `ρ = z_E′ / cos θ′`, so it is the cos⁴ law in the image-side angle `θ′`, whose tangent is the
//! object-side field angle's divided by the pupil magnification (`tan θ′ = tan θ / m_p`): a thin
//! lens (`m_p = 1`) falls off as `cos⁴ θ`, a retrofocus lens (`m_p > 1`) less. A tilted sensor
//! puts the pixels on one side of S nearer the exit pupil, so close to the axis there the ratio
//! can exceed 1 slightly.
//!
//! Not modelled: the pupil's own aberrations and vignetting by the lens's barrel (a real lens's
//! relative illumination is measured, not computed), veiling glare, defocus and MTF, and the
//! spectrum (one wavelength).

use nalgebra::{Point2, Point3};

use crate::optics::PhysicalCamera;
use crate::radiometry::SensorNoise;
use etendue_radiometry::{
    electrons_per_radiance_s as plain_electrons, sensor_irradiance_per_radiance,
};

/// The camera equation's geometry at `pixel`: the irradiance on the sensor there (W/m²) per unit
/// radiance (W/(m²·sr)) of the scene along the pixel's chief ray, through a lossless lens. It is
/// a solid angle (sr): `Ω′ · cos θ_s` of the module docs. Zero where the sensor faces away from
/// the exit pupil.
#[must_use]
pub fn irradiance_per_radiance(camera: &PhysicalCamera, pixel: &Point2<f64>) -> f64 {
    let exit = Point3::new(0.0, 0.0, camera.optics().cardinal_points().exit_pupil);
    let ray = exit - camera.optics().sensor_point(pixel);
    let rho = ray.norm();
    let cos_pupil = ray.z / rho;
    let cos_sensor = camera.optics().sensor_plane().normal.dot(&ray) / rho;
    sensor_irradiance_per_radiance(
        camera.optics().exit_pupil_diameter_m(),
        rho,
        cos_pupil,
        cos_sensor,
    )
}

/// The relative illumination at `pixel`: its [`irradiance_per_radiance`] over the principal
/// point's. `cos⁴` of the image-side field angle for an untilted sensor (module docs).
#[must_use]
pub fn relative_illumination(camera: &PhysicalCamera, pixel: &Point2<f64>) -> f64 {
    irradiance_per_radiance(camera, pixel) / on_axis(camera)
}

fn on_axis(camera: &PhysicalCamera) -> f64 {
    let [cx, cy] = camera.optics().principal_point();
    irradiance_per_radiance(camera, &Point2::new(cx, cy))
}

/// The electrons per second that the pixel at the principal point collects per unit radiance
/// (W/(m²·sr)) of the scene, at `wavelength_m`, through a lens of transmission
/// `lens_transmission`: `QE · T · E₀/L · pitch² / (h·c/λ)`, one second of [`signal`](crate::radiometry::signal). Dark
/// current is not included. Another pixel collects [`relative_illumination`] times this.
#[must_use]
pub fn electrons_per_radiance_s(
    camera: &PhysicalCamera,
    sensor: &SensorNoise,
    wavelength_m: f64,
    lens_transmission: f64,
) -> f64 {
    plain_electrons(
        on_axis(camera),
        camera.optics().pixel_pitch_m(),
        lens_transmission,
        sensor.qe,
        wavelength_m,
    )
}
