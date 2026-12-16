//! A laser line on a covered target: where its stripe scatters, and what a camera images of it.
//!
//! A scene's cover says where a laser line scatters ([`LaserScatter`], calibration-rs's
//! `laser_scatter`):
//!
//! - **`cover_top`** (a matte or anti-glare top): the stripe is the fan's cut with the plane the
//!   cover's thickness above the pattern, and the cameras see its points directly.
//! - **`pattern`** (a clear cover, the default for one): each ray of the fan refracts entering
//!   the cover and scatters on the pattern under it, and a camera sees that point through the
//!   cover, where its refracted ray leaves the top face ([`crate::gt::seen_through`], as for
//!   the pattern's own features).
//!
//! The refraction itself is `etendue_core::laser::cover`'s; this module applies it to a stripe.

use etendue_core::laser::cover::refract_to_pattern;
pub use etendue_scene::LaserScatter;
use etendue_scene::{LaserSpec, TargetSpec};
use nalgebra::{Isometry3, Point3};
use vision_calibration_core::TargetCover;

use crate::gt::{BoardPoint, seen_through};
use crate::laser::{StripeSurface, beam_widths, stripe};
use crate::{Error, Result};

/// A target's cover as a laser line meets it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaserCover {
    /// The cover (calibration-rs's: thickness and index).
    pub cover: TargetCover,
    /// Where the line scatters.
    pub scatter: LaserScatter,
}

/// A laser's stripe on a target at one capture.
#[derive(Clone, Debug, PartialEq)]
pub struct CoveredStripe {
    /// The points the line scatters at, in the target frame: on the cover's top face
    /// (`z` the thickness) or on the pattern (`z = 0`).
    pub points: Vec<BoardPoint>,
    /// The beam's `1/e²` diameter at each point, metres.
    pub width_m: Vec<f64>,
}

impl LaserCover {
    /// The cover of `target`'s surface, if it has one.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidInput`] for a cover calibration-rs does not take (a thickness that is
    /// not finite, an index below 1).
    pub fn of(target: &TargetSpec) -> Result<Option<Self>> {
        let Some(c) = target.surface.as_ref().and_then(|s| s.cover.as_ref()) else {
            return Ok(None);
        };
        let cover = TargetCover::new(c.thickness_m, c.refractive_index)
            .map_err(|e| Error::InvalidInput(format!("target `{}`: cover: {e}", target.id)))?;
        Ok(Some(Self {
            cover,
            scatter: c.laser_scatter(),
        }))
    }

    /// The stripe `laser` paints on a planar target of `extent_m` under this cover: the points
    /// it scatters at, about `spacing_m` apart ([`crate::laser::stripe`] on the top face; on
    /// the pattern, each of those rays refracted down, those that land on the extent).
    ///
    /// # Errors
    ///
    /// As [`crate::laser::stripe`].
    pub fn stripe(
        &self,
        laser: &LaserSpec,
        world_se3_laser: &Isometry3<f64>,
        world_se3_target: &Isometry3<f64>,
        extent_m: [f64; 2],
        spacing_m: f64,
    ) -> Result<CoveredStripe> {
        let t = self.cover.thickness_m();
        let world_se3_top = world_se3_target * Isometry3::translation(0.0, 0.0, t);
        // Where the fan meets the top face, in the top face's frame.
        let on_top = stripe(
            laser,
            world_se3_laser,
            &world_se3_top,
            StripeSurface::Plane(extent_m),
            spacing_m,
        )?;
        match self.scatter {
            LaserScatter::CoverTop => {
                let width_m = beam_widths(laser, world_se3_laser, &world_se3_top, &on_top)?;
                let points = on_top
                    .into_iter()
                    .map(|mut p| {
                        let at = p.xyz();
                        p.xyz_m = Some([at.x, at.y, at.z + t]);
                        p
                    })
                    .collect();
                Ok(CoveredStripe { points, width_m })
            }
            LaserScatter::Pattern => {
                let apex =
                    world_se3_target.inverse() * Point3::from(world_se3_laser.translation.vector);
                let [hx, hy] = [0.5 * extent_m[0], 0.5 * extent_m[1]];
                let points: Vec<BoardPoint> = on_top
                    .iter()
                    .filter_map(|e| {
                        let entry = Point3::new(e.position_m[0], e.position_m[1], t);
                        let p = refract_to_pattern(&self.cover, &entry, &(entry - apex))?;
                        (p.x.abs() <= hx && p.y.abs() <= hy)
                            .then(|| BoardPoint::planar([p.x, p.y], None, None))
                    })
                    .collect();
                let width_m = beam_widths(laser, world_se3_laser, world_se3_target, &points)?;
                Ok(CoveredStripe { points, width_m })
            }
        }
    }

    /// The points a camera centred at `eye` (target frame) images for the stripe's `points`:
    /// the points themselves on the top face, where each one's refracted ray leaves the cover
    /// for a line on the pattern.
    ///
    /// # Errors
    ///
    /// As [`seen_through`], for a line on the pattern.
    pub fn seen(&self, eye: &Point3<f64>, points: &[BoardPoint]) -> Result<Vec<BoardPoint>> {
        match self.scatter {
            LaserScatter::CoverTop => Ok(points.to_vec()),
            LaserScatter::Pattern => seen_through(&self.cover, eye, points),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use etendue_scene::FrameRef;
    use nalgebra::{Translation3, UnitQuaternion, Vector3};

    const T: f64 = 0.00155;
    const N: f64 = 1.5;

    fn laser() -> LaserSpec {
        LaserSpec {
            id: "laser".into(),
            parent: FrameRef::world(),
            parent_se3_self: Isometry3::identity(),
            fan_half_angle: 0.4,
            fan_length: 2.0,
            wavelength_nm: 405.0,
            beam_waist_m: 1e-4,
            waist_distance_m: None,
            power_w: None,
            camera: None,
        }
    }

    fn cover(scatter: LaserScatter) -> LaserCover {
        LaserCover {
            cover: TargetCover::new(T, N).unwrap(),
            scatter,
        }
    }

    /// A laser `height` above the target, its central ray tilted `incidence` from the target's
    /// normal in the x–z plane, the fan along y: the stripe is the line `x = const`.
    fn posed(incidence: f64, height: f64) -> Isometry3<f64> {
        let x = height * incidence.tan();
        Isometry3::from_parts(
            Translation3::new(-x, 0.0, height),
            // The laser's +Z (central ray) down and toward +x; its fan (+Y) along y.
            UnitQuaternion::from_axis_angle(&Vector3::y_axis(), std::f64::consts::PI - incidence),
        )
    }

    /// Where a camera at `eye` sees a point of the pattern, by Snell's law in angles and
    /// bisection (no shared code with the model): the lateral position on the top face.
    fn seen_at(eye: [f64; 2], p: f64) -> f64 {
        // 1-D: the eye at (eye[0], eye[1] = height above the pattern), the point at x = p.
        let d = eye[0] - p;
        let g = |tc: f64| {
            let sa = N * tc.sin();
            T * tc.tan() + (eye[1] - T) * sa / (1.0 - sa * sa).sqrt() - d.abs()
        };
        let (mut lo, mut hi) = (0.0_f64, (1.0 / N).asin() * (1.0 - 1e-15));
        for _ in 0..200 {
            let mid = 0.5 * (lo + hi);
            if g(mid) < 0.0 { lo = mid } else { hi = mid }
        }
        p + d.signum() * T * (0.5 * (lo + hi)).tan()
    }

    /// The closed form of the stripe's offset, derived here from Snell's law in angles: a
    /// sheet at incidence `θ` meets the top face at `x_E` and the pattern at
    /// `x_E + t·tan(asin(sin θ / n))`, where an unrefracted sheet would reach
    /// `x_E + t·tan θ` (no cover) and the top-face model stays at `x_E`.
    #[test]
    fn the_stripe_s_offset_is_the_closed_form_over_thickness_and_incidence() {
        // A fan wider than the target, so the stripe is cut by the extent, symmetric about y = 0.
        let l = LaserSpec {
            fan_half_angle: 1.0,
            ..laser()
        };
        let world_se3_target = Isometry3::identity();
        for thickness in [0.0005, T, 0.003] {
            for deg in [0.0_f64, 10.0, 20.0, 30.0, 45.0, 60.0] {
                let theta = deg.to_radians();
                let pose = posed(theta, 0.2);
                let c = LaserCover {
                    cover: TargetCover::new(thickness, N).unwrap(),
                    scatter: LaserScatter::Pattern,
                };
                let stripe = |c: &LaserCover| {
                    // An odd number of points, so the middle one is the mid-fan ray.
                    c.stripe(&l, &pose, &world_se3_target, [0.3, 0.2], 2.1e-3)
                        .unwrap()
                };
                let on_pattern = stripe(&c);
                let on_top = stripe(&LaserCover {
                    scatter: LaserScatter::CoverTop,
                    ..c
                });
                assert!(on_pattern.points.len() > 80, "{deg}°");
                assert_eq!(on_pattern.points.len() % 2, 1);
                assert_eq!(on_top.points.len() % 2, 1);
                // The mid-fan ray is in the plane of incidence: the 1-D closed form.
                let mid = |s: &CoveredStripe| s.points[s.points.len() / 2].xyz();
                let (e, p) = (mid(&on_top), mid(&on_pattern));
                assert_eq!(e.z, thickness);
                assert_eq!(p.z, 0.0);
                // The top face is `thickness` nearer the laser: the sheet meets it this far
                // short of where it would meet the bare pattern (x = 0).
                assert!((e.x + thickness * theta.tan()).abs() < 1e-12, "{deg}°");
                let offset = thickness * (theta.sin() / N).asin().tan();
                assert!(
                    (p.x - e.x - offset).abs() < 1e-12,
                    "t {thickness}, {deg}°: {} against {offset}",
                    p.x - e.x
                );
                assert!(p.y.abs() < 1e-9 && e.y.abs() < 1e-9, "{} {}", p.y, e.y);
            }
        }
    }

    /// Off the plane of incidence a fan's ray refracts more steeply, so the line on the
    /// pattern is not the sheet's straight continuation: it bows by the difference.
    #[test]
    fn the_line_on_the_pattern_is_not_a_plane_s_cut() {
        let pose = posed(30f64.to_radians(), 0.2);
        let s = cover(LaserScatter::Pattern)
            .stripe(&laser(), &pose, &Isometry3::identity(), [0.3, 0.3], 1e-3)
            .unwrap();
        let x: Vec<f64> = s.points.iter().map(|p| p.position_m[0]).collect();
        let (mid, end) = (x[x.len() / 2], x[0]);
        // Mid-fan and 22° along the fan differ by micrometres, not zero.
        assert!(
            (mid - end).abs() > 1e-6 && (mid - end).abs() < 1e-4,
            "{}",
            mid - end
        );
    }

    /// What a camera images: the top-face point itself, or the pattern point where its ray
    /// leaves the cover, against Snell's law by bisection.
    #[test]
    fn a_camera_sees_the_pattern_s_line_through_the_cover() {
        let pose = posed(25f64.to_radians(), 0.2);
        let eye = Point3::new(0.07, 0.0, 0.18);
        for scatter in [LaserScatter::CoverTop, LaserScatter::Pattern] {
            let c = cover(scatter);
            let s = c
                .stripe(&laser(), &pose, &Isometry3::identity(), [0.3, 0.2], 1e-3)
                .unwrap();
            let seen = c.seen(&eye, &s.points).unwrap();
            let (p, q) = (
                s.points[s.points.len() / 2].xyz(),
                seen[seen.len() / 2].xyz(),
            );
            assert_eq!(q.z, T, "seen on the top face");
            match scatter {
                LaserScatter::CoverTop => assert_eq!(p, q),
                LaserScatter::Pattern => {
                    assert!((q.x - seen_at([eye.x, eye.z], p.x)).abs() < 1e-12);
                }
            }
        }
    }
}
