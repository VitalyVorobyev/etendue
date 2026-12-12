//! Physical and calibrated sensor tilt.

use nalgebra::Vector3;

use crate::Result;
use crate::error::invalid;

/// The largest sensor tilt about either axis (radians) the model takes: 45°. Scheimpflug
/// adapters reach about 15°; beyond 45° a sensor is no longer an image plane in any useful sense.
pub const MAX_SENSOR_TILT_RAD: f64 = std::f64::consts::FRAC_PI_4;

/// The sensor normal for tilt `[τx, τy]`.
fn normal(tilt: [f64; 2]) -> Vector3<f64> {
    let (sx, cx) = (libm::sin(tilt[0]), libm::cos(tilt[0]));
    let (sy, cy) = (libm::sin(tilt[1]), libm::cos(tilt[1]));
    Vector3::new(sy, -cy * sx, cy * cx)
}

/// The tilt whose normal is `n` (any length, `n_z > 0`).
fn tilt_of(n: &Vector3<f64>) -> [f64; 2] {
    let n = n.normalize();
    [libm::atan2(-n.y, n.z), libm::asin(n.x.clamp(-1.0, 1.0))]
}

fn check(name: &str, tilt: [f64; 2], pupil_magnification: f64) -> Result<()> {
    let right = std::f64::consts::FRAC_PI_2;
    if !(pupil_magnification.is_finite() && pupil_magnification > 0.0) {
        return Err(invalid(format!(
            "the pupil magnification must be positive and finite, got {pupil_magnification}"
        )));
    }
    if !tilt.iter().all(|t| t.is_finite() && t.abs() < right) {
        return Err(invalid(format!(
            "the {name} tilt must be finite and under 90° about each axis, got {tilt:?} rad"
        )));
    }
    Ok(())
}

/// The calibrated (calibration-rs model) tilt `τ′` of a sensor at physical tilt `τ` behind a lens
/// of pupil magnification `m_p` ([`physical_tilt_from_model`]): exact about one axis; about both, the tilt of the
/// exact homography's last row.
///
/// # Errors
///
/// [`crate::Error::InvalidInput`] for a non-finite tilt, one of 90° or more, or a pupil
/// magnification that is not positive and finite.
pub fn model_tilt_from_physical(
    physical_tilt: [f64; 2],
    pupil_magnification: f64,
) -> Result<[f64; 2]> {
    check("physical", physical_tilt, pupil_magnification)?;
    Ok(to_model(physical_tilt, pupil_magnification))
}

/// [`model_tilt_from_physical`] for inputs known to be valid.
pub(crate) fn to_model(physical_tilt: [f64; 2], m: f64) -> [f64; 2] {
    let n = normal(physical_tilt);
    tilt_of(&Vector3::new(n.x / m, n.y / m, n.z))
}

/// The physical tilt `τ` of a sensor whose calibrated (calibration-rs model) tilt is `τ′`, behind
/// a lens of pupil magnification `m_p` (docs below): the inverse of
/// [`model_tilt_from_physical`]. Exact about one axis (`tan τ = m_p tan τ′`); about both, the best
/// a skew-free model allows, with the error bounded below.
///
/// # Errors
///
/// As [`model_tilt_from_physical`].
///
/// The **physical tilt** `τ = [τx, τy]` is the sensor's own tilt about the image-plane datum S
/// ([`crate::SensorPlane`]): what a Scheimpflug adapter is set to, and what puts the plane of best
/// focus where it is. The **model tilt** `τ′` is calibration-rs's (OpenCV's) `ScheimpflugParams`:
/// what a calibration recovers. Both use the same rotation (`Ry(τy) · Rx(τx)`, OpenCV's signs), so
/// a sensor normal is `n(τ) = (sin τy, −cos τy sin τx, cos τy cos τx)`.
///
/// The chief rays leave the exit pupil with their slopes divided by the pupil magnification `m_p`,
/// so the exact map from the projection frame's normalised coordinates to pixels is a homography
/// whose last row is `(n_x / m_p, n_y / m_p, n_z)`: the line the sensor's tilt sends to infinity.
/// calibration-rs's `K · H(τ′)` has last row `n(τ′)`, and a calibration (and etendue-core's
/// `PhysicalCamera`) identifies τ′ by it. So
///
/// ```text
/// n(τ′) ∝ (n_x(τ) / m_p, n_y(τ) / m_p, n_z(τ))           (model_tilt_from_physical)
/// n(τ)  ∝ (m_p n_x(τ′), m_p n_y(τ′), n_z(τ′))            (physical_tilt_from_model)
/// ```
///
/// which is `tan τx = m_p tan τx′` and `tan τy = m_p tan τy′ / √(cos²τx′ + m_p² sin²τx′)`.
///
/// - **About one axis** (or with `m_p = 1`) both are exact: `tan τ = m_p tan τ′`, and the camera
///   is calibration-rs's model exactly.
/// - **About both axes with `m_p ≠ 1`** the camera has a skew (etendue-core's `PhysicalCamera`
///   docs give the proof): `Ω = H Hᵀ` has a skew term, and neither a tilt nor a rotation of the
///   projection frame removes it, so no skew-free model holds the camera. The conversion is the
///   exact inverse of the homography's last row; with that row matched, the camera is the model
///   up to an affine `K` with an off-diagonal term, and the error any skew-free model leaves is
///   the camera's skew. Over `|τ| ≤ 15°` on one axis, `≤ 1°` on the other and `m_p ∈ [0.5, 3]`,
///   that skew is at most `1.3e-2` of the focal length (at `m_p = 0.5`, (15°, 1°)), `3.9e-3` at
///   `m_p = 2.3`: about 7 px and 2.1 px at 540 px from the principal point. It grows with the
///   second axis's tilt, linearly. The per-axis rule `tan τ = m_p tan τ′` differs from this
///   conversion in `τy` only, by at most `0.087°` there (relative
///   `1 − √(cos²τx′ + m_p² sin²τx′)`). Both bounds are tested (`tests/tilt_conversion.rs`).
pub fn physical_tilt_from_model(
    model_tilt: [f64; 2],
    pupil_magnification: f64,
) -> Result<[f64; 2]> {
    check("model", model_tilt, pupil_magnification)?;
    let n = normal(model_tilt);
    let m = pupil_magnification;
    Ok(tilt_of(&Vector3::new(m * n.x, m * n.y, n.z)))
}
