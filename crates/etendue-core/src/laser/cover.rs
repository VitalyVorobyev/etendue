//! A laser line on a target under a clear cover: where it scatters and where it is seen.
//!
//! A clear cover (a display's front glass) passes the laser's sheet. Each ray of the fan
//! refracts entering the cover's top face at `E`, scatters on the pattern at `P`, and a camera
//! sees `P` through the cover, along the ray that leaves the top face at `Q`:
//!
//! ```text
//!   apex A                      camera C
//!       ╲                         ╱
//!        ╲ θ_l               θ_c ╱
//!  ───────E─────────────────────Q──────── z = t   (top face, air above)
//!          ╲ θ'_l         θ'_c ╱                  sin θ = n sin θ'
//!           ╲                 ╱
//!  ──────────╲───────P───────╱─────────── z = 0   (pattern)
//! ```
//!
//! All points are in the target frame: the pattern on `z = 0`, the cover from there to
//! `z = t` on the +Z side, where the laser and the cameras are.
//!
//! - `E → P` is closed form ([`refract_to_pattern`]): the ray's tangential direction is kept
//!   and Snell's law gives its slope, so `P = E + t·u∥/√(n² − |u∥|²) − t·ẑ` for a unit
//!   direction `u` with tangential part `u∥`.
//! - `P → Q` is calibration-rs's exit point (`TargetCover::exit_point`, the one a covered
//!   target's features are seen through), with the camera's projection centre.
//! - `P → E` for a given apex is the same exit point with the apex in place of the camera
//!   ([`laser_entry_point`]): the light path is reversible.
//!
//! The laser's plane holds `A` and `E`, never `P`: a fan is not a plane inside the cover (a
//! ray along the line refracts more steeply than one across it), which is why the apex is
//! part of the model.
//!
//! [`refract_to_pattern`] and [`laser_entry_point`] are calibration-rs's
//! `cover_refract_to_pattern` and `cover_laser_entry_point` (1.5.0, with the `pattern` laser
//! scatter) in etendue's frames; `etendue calibrate`'s `pattern` closed loop (G5.3) checks
//! that the two agree. Only `+ − × ÷` and `sqrt` are used, so the values are the same bits
//! natively and in wasm.

use nalgebra::{Point3, Vector3};
use vision_calibration_core::TargetCover;

/// The pattern point lit by a ray that enters `cover`'s top face at `entry` travelling along
/// `direction` (any length, `z < 0`: into the cover), in the target frame. The path being
/// reversible, it is also the pattern point a camera sees along that ray.
///
/// `None` for a ray that does not point into the cover.
#[must_use]
pub fn refract_to_pattern(
    cover: &TargetCover,
    entry: &Point3<f64>,
    direction: &Vector3<f64>,
) -> Option<Point3<f64>> {
    if !(direction.z.is_finite() && direction.z < 0.0) {
        return None;
    }
    let (t, n) = (cover.thickness_m(), cover.refractive_index());
    let norm2 = direction.norm_squared();
    // sin² of the angle in air; the lateral run per unit of the tangential direction is
    // t / √(n² − sin²θ) / |direction|.
    let sin2 = (direction.x * direction.x + direction.y * direction.y) / norm2;
    let scale = t / ((n * n - sin2) * norm2).sqrt();
    Some(Point3::new(
        entry.x + scale * direction.x,
        entry.y + scale * direction.y,
        entry.z - t,
    ))
}

/// Where the light of a laser with its fan's apex at `apex` entered `cover`'s top face to
/// reach the pattern point `pattern` (target frame): calibration-rs's exit point with the
/// apex in place of the camera centre. The laser's plane holds this point.
#[must_use]
pub fn laser_entry_point(
    cover: &TargetCover,
    apex: &Point3<f64>,
    pattern: &Point3<f64>,
) -> Point3<f64> {
    cover.exit_point(apex, pattern)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover() -> TargetCover {
        TargetCover::new(0.00155, 1.5).unwrap()
    }

    /// Snell's law by angles, independent of the vector form: a ray at `theta` from the normal
    /// runs `t·tan(asin(sin θ / n))` sideways through the cover.
    #[test]
    fn the_lateral_run_is_snell_s() {
        let c = cover();
        for deg in [0.0_f64, 10.0, 25.0, 40.0, 55.0, 70.0] {
            let theta = deg.to_radians();
            for azimuth in [0.3_f64, 2.0, 4.4] {
                let dir = Vector3::new(
                    theta.sin() * azimuth.cos(),
                    theta.sin() * azimuth.sin(),
                    -theta.cos(),
                ) * 3.7;
                let entry = Point3::new(0.01, -0.02, c.thickness_m());
                let p = refract_to_pattern(&c, &entry, &dir).unwrap();
                let run = c.thickness_m() * (theta.sin() / c.refractive_index()).asin().tan();
                assert!(p.z.abs() < 1e-18, "on the pattern");
                let (dx, dy) = (p.x - entry.x, p.y - entry.y);
                assert!((dx.hypot(dy) - run).abs() < 1e-15, "{deg}°: {dx} {dy}");
                // Sideways along the ray's own azimuth.
                assert!((dx * azimuth.sin() - dy * azimuth.cos()).abs() < 1e-15);
            }
        }
    }

    #[test]
    fn a_ray_leaving_the_cover_lights_nothing() {
        let entry = Point3::new(0.0, 0.0, 0.00155);
        assert!(refract_to_pattern(&cover(), &entry, &Vector3::new(0.1, 0.0, 0.2)).is_none());
        assert!(refract_to_pattern(&cover(), &entry, &Vector3::new(0.1, 0.0, 0.0)).is_none());
    }

    /// The two maps are each other's inverse: the entry point of the pattern point a ray lights
    /// is where the ray entered.
    #[test]
    fn the_entry_point_inverts_the_refraction() {
        let c = cover();
        let apex = Point3::new(0.03, -0.05, 0.18);
        for (x, y) in [(0.0, 0.0), (0.06, 0.02), (-0.08, 0.07), (0.03, -0.05)] {
            let entry = Point3::new(x, y, c.thickness_m());
            let p = refract_to_pattern(&c, &entry, &(entry - apex)).unwrap();
            let back = laser_entry_point(&c, &apex, &p);
            assert!((back - entry).norm() < 1e-15, "{x} {y}: {}", back - entry);
        }
    }
}
