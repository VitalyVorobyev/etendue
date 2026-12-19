//! A real lens's point spread: the pupil rule, a point's spot on the sensor and its moments, and
//! the image of a small planar feature under the spatially varying spot (the P29 step 3b study).

use nalgebra::{Isometry3, Matrix2, Point2, Point3, Vector2};

use super::aberration::RealLens;
use super::sample::{apply, concentric, halton, homography, symmetry};
use crate::{Error, Result};

/// A quasi-Monte-Carlo rule over the pupil, a unit Gaussian and a pixel's box, each point under
/// the 8 symmetries of the square (as the reference image's: the rule's odd moments vanish).
pub struct PupilRule {
    /// Pupil coordinates, the unit disc.
    pub pupil: Vec<Vector2<f64>>,
    /// Unit Gaussian offsets.
    gauss: Vec<[f64; 2]>,
    /// Offsets over a pixel, `[−½, ½]²`.
    pixel: Vec<[f64; 2]>,
}

impl PupilRule {
    /// A rule of `samples` points (a multiple of 8 keeps the symmetries whole).
    #[must_use]
    pub fn new(samples: u64) -> Self {
        let (mut pupil, mut gauss, mut pixel) = (Vec::new(), Vec::new(), Vec::new());
        for k in 0..samples {
            let i = k / 8 + 1;
            let u = symmetry(concentric(halton(i, 2), halton(i, 3)), k % 8);
            pupil.push(Vector2::new(u[0], u[1]));
            let r = (-2.0 * libm::log(1.0 - halton(i, 5))).sqrt();
            let phi = std::f64::consts::TAU * halton(i, 7);
            gauss.push(symmetry([r * libm::cos(phi), r * libm::sin(phi)], k % 8));
            pixel.push(symmetry([halton(i, 11) - 0.5, halton(i, 13) - 0.5], k % 8));
        }
        Self {
            pupil,
            gauss,
            pixel,
        }
    }
}

/// The geometric spot of a point on the sensor, px, about its true projection
/// ([`RealLens::chief_pixel`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// The fraction of the pupil the lens passes.
    pub transmitted: f64,
    /// The spot's centroid minus the true projection.
    pub centroid_px: Vector2<f64>,
    /// The covariance about the centroid, px².
    pub covariance_px2: Matrix2<f64>,
    /// The third central moments `[uuu, uuv, uvv, vvv]`, px³.
    pub third_px3: [f64; 4],
}

impl Spot {
    /// `√(tr Σ / 2)`, px.
    #[must_use]
    pub fn sigma_px(&self) -> f64 {
        (self.covariance_px2.trace() / 2.0).sqrt()
    }

    /// The third central moment along the unit direction `d`, px³.
    #[must_use]
    pub fn third_along(&self, d: &Vector2<f64>) -> f64 {
        let [a, b, c, e] = self.third_px3;
        a * d.x * d.x * d.x
            + 3.0 * b * d.x * d.x * d.y
            + 3.0 * c * d.x * d.y * d.y
            + e * d.y * d.y * d.y
    }
}

/// A small image: `values` row-major, its first pixel at `origin`.
#[derive(Clone, Debug)]
pub struct Patch {
    /// The pixel of `values[0]`.
    pub origin: [i64; 2],
    /// Pixels per row.
    pub width: usize,
    /// Rows.
    pub height: usize,
    /// The irradiance, in the radiance's units.
    pub values: Vec<f64>,
}

impl Patch {
    /// The value at patch column `i`, row `j`.
    #[must_use]
    pub fn at(&self, i: usize, j: usize) -> f64 {
        self.values[j * self.width + i]
    }
}

impl RealLens<'_> {
    /// The spot of `point` (mechanical frame) by `rule`.
    ///
    /// # Errors
    ///
    /// As [`RealLens::bundle`]; [`Error::InvalidInput`] when the lens passes no ray.
    pub fn spot(&self, point: &Point3<f64>, rule: &PupilRule) -> Result<Spot> {
        let bundle = self.bundle(point)?;
        let chief = self.chief_pixel(point)?;
        let hits: Vec<Vector2<f64>> = rule
            .pupil
            .iter()
            .filter(|u| self.passes(&bundle, u))
            .filter_map(|u| self.ray_pixel(&bundle, u))
            .map(|q| q - chief)
            .collect();
        if hits.is_empty() {
            return Err(Error::InvalidInput("the lens passes no ray".into()));
        }
        let n = hits.len() as f64;
        let mean = hits.iter().sum::<Vector2<f64>>() / n;
        let mut cov = Matrix2::zeros();
        let mut third = [0.0; 4];
        for h in &hits {
            let d = h - mean;
            cov += d * d.transpose();
            third[0] += d.x * d.x * d.x;
            third[1] += d.x * d.x * d.y;
            third[2] += d.x * d.y * d.y;
            third[3] += d.y * d.y * d.y;
        }
        Ok(Spot {
            transmitted: n / rule.pupil.len() as f64,
            centroid_px: mean,
            covariance_px2: cov / n,
            third_px3: third.map(|t| t / n),
        })
    }

    /// The image of a planar feature: the plane `z = 0` of `mech_se3_plane` with radiance
    /// `radiance` at plane point `[x, y]` (m), over the pixels `origin .. origin + size`.
    ///
    /// Each pupil point sees the plane through its own map, here the homography through the four
    /// points `centre ± half_extent_m` (exact for the ideal lens; the aberrations vary slowly
    /// across a feature). As in the reference image ([`super::Planar::image`]) every source's
    /// light is spread evenly over the pupil it passes: the pixel takes, per pupil point, the
    /// radiance of the plane point it sees times the Jacobian of that point's true projection
    /// against the pixel, which conserves each source's flux (a uniformly filled pupil; the
    /// Lambertian weighting, a known first-order term of the ideal lens, is left out). The pupil
    /// is clipped as at `centre`. Every sample also moves by a Gaussian of `gaussian_sigma_px`
    /// (diffraction) and over the pixel's box.
    ///
    /// # Errors
    ///
    /// As [`RealLens::bundle`]; [`Error::InvalidInput`] when a ray misses the sensor or a map is
    /// singular.
    #[allow(clippy::too_many_arguments)]
    pub fn patch(
        &self,
        mech_se3_plane: &Isometry3<f64>,
        centre: [f64; 2],
        half_extent_m: f64,
        radiance: &dyn Fn([f64; 2]) -> f64,
        rule: &PupilRule,
        gaussian_sigma_px: f64,
        origin: [i64; 2],
        size: [usize; 2],
    ) -> Result<Patch> {
        let h = half_extent_m;
        let corners = [[-h, -h], [h, -h], [-h, h], [h, h]]
            .map(|[dx, dy]| Point2::new(centre[0] + dx, centre[1] + dy));
        let mut bundles = Vec::with_capacity(4);
        let mut chief = [Point2::origin(); 4];
        for (c, chief) in corners.iter().zip(&mut chief) {
            let point = mech_se3_plane * Point3::new(c.x, c.y, 0.0);
            bundles.push(self.bundle(&point)?);
            *chief = self.chief_pixel(&point)?;
        }
        let middle = self.bundle(&(mech_se3_plane * Point3::new(centre[0], centre[1], 0.0)))?;
        let singular = || Error::InvalidInput("a singular pupil map".into());
        // Per passed sample: pixel → plane, pixel → true projection and its determinant, and the
        // sample's offset on the sensor.
        let mut maps = Vec::with_capacity(rule.pupil.len());
        for (k, u) in rule.pupil.iter().enumerate() {
            if !self.passes(&middle, u) {
                continue;
            }
            let mut pixels = [Point2::origin(); 4];
            for (pixel, bundle) in pixels.iter_mut().zip(&bundles) {
                *pixel = self
                    .ray_pixel(bundle, u)
                    .ok_or_else(|| Error::InvalidInput("a ray misses the sensor".into()))?;
            }
            let to_plane = homography(&pixels, &corners).ok_or_else(singular)?;
            let to_chief = homography(&pixels, &chief).ok_or_else(singular)?;
            let (g, b) = (rule.gauss[k], rule.pixel[k]);
            maps.push((
                to_plane,
                to_chief,
                to_chief.determinant(),
                [
                    g[0] * gaussian_sigma_px + b[0],
                    g[1] * gaussian_sigma_px + b[1],
                ],
            ));
        }
        if maps.is_empty() {
            return Err(Error::InvalidInput("the lens passes no ray".into()));
        }
        let mut values = Vec::with_capacity(size[0] * size[1]);
        for j in 0..size[1] {
            for i in 0..size[0] {
                let (qx, qy) = ((origin[0] + i as i64) as f64, (origin[1] + j as i64) as f64);
                let sum: f64 = maps
                    .iter()
                    .map(|(to_plane, to_chief, det, o)| {
                        let (x, y, _) = apply(to_plane, qx - o[0], qy - o[1]);
                        let (_, _, w) = apply(to_chief, qx - o[0], qy - o[1]);
                        radiance([x, y]) * (det / (w * w * w)).abs()
                    })
                    .sum();
                values.push(sum / maps.len() as f64);
            }
        }
        Ok(Patch {
            origin,
            width: size[0],
            height: size[1],
            values,
        })
    }
}

#[cfg(test)]
mod tests {
    use etendue_core::optics::{CameraOptics, Lens, PupilWeighting};

    use super::*;
    use crate::blur::reference::aberration::{Aberrations, Seidel, Vignette};

    fn optics(tilt: [f64; 2]) -> CameraOptics {
        CameraOptics::new(Lens::new(0.008, 4.0), 6.9e-6, 0.15, tilt, [360.0, 270.0]).unwrap()
    }

    #[test]
    fn the_ideal_lens_has_the_exact_footprint() {
        let optics = optics([-0.0873, 0.0]);
        let lens = RealLens {
            optics: &optics,
            aberrations: Aberrations::default(),
        };
        let rule = PupilRule::new(8192);
        for p in [
            Point3::new(0.02, -0.03, 0.11),
            Point3::new(-0.03, 0.02, 0.2),
        ] {
            let spot = lens.spot(&p, &rule).unwrap();
            let exact = optics
                .defocus_footprint(&p, &PupilWeighting::Uniform)
                .unwrap();
            assert!((spot.centroid_px - exact.centroid_offset_px).norm() < 2e-3);
            let scale = exact.covariance_px2.norm();
            assert!((spot.covariance_px2 - exact.covariance_px2).norm() < 2e-3 * scale);
            assert_eq!(
                lens.chief_pixel(&p).unwrap(),
                lens.paraxial_pixel(&p).unwrap()
            );
        }
    }

    #[test]
    fn a_walked_pupil_projects_from_the_walked_centre() {
        // Untilted: the chief ray of a defocused point is the central projection from the point
        // where its ray crosses the axis, e_w tan²θ ahead of E; an in-focus point does not move.
        let optics = optics([0.0, 0.0]);
        let walk = -0.006;
        let lens = RealLens {
            optics: &optics,
            aberrations: Aberrations {
                pupil_walk_m: walk,
                ..Aberrations::default()
            },
        };
        let e = optics.cardinal_points().entrance_pupil;
        let p = Point3::new(0.03, 0.01, 0.1);
        let r = p.xy().coords.norm();
        let mut w = 0.0;
        for _ in 0..50 {
            w = walk * (r / (p.z - e - w)).powi(2);
        }
        let rho = optics.entrance_pupil_diameter_m() / 2.0;
        let centre = lens.bundle(&p).unwrap().centre();
        assert!((centre + p.xy().coords / (p.z - e - w) * (w / rho)).norm() < 1e-12);
        // The same direction from the walked centre, at the focus distance: the same pixel.
        let focus = optics.focus_distance_m();
        let on_focus =
            Point3::from((p.xy().coords * ((focus - e - w) / (p.z - e - w))).push(focus));
        let moved = lens.chief_pixel(&p).unwrap();
        assert!((moved - lens.chief_pixel(&on_focus).unwrap()).norm() < 1e-6);
        assert!((moved - lens.paraxial_pixel(&p).unwrap()).norm() > 0.05);
        let still = lens.chief_pixel(&on_focus).unwrap() - lens.paraxial_pixel(&on_focus).unwrap();
        assert!(still.norm() < 1e-9);
    }

    #[test]
    fn coma_skews_the_spot_and_a_clipped_pupil_moves_it() {
        let optics = optics([0.0, 0.0]);
        let rule = PupilRule::new(4096);
        let p = Point3::new(0.0, 0.03, 0.12);
        let radial = Vector2::new(0.0, -1.0);
        let with = |aberrations| {
            RealLens {
                optics: &optics,
                aberrations,
            }
            .spot(&p, &rule)
            .unwrap()
        };
        let ideal = with(Aberrations::default());
        assert!(ideal.third_along(&radial).abs() < 1e-6 && ideal.centroid_px.norm() < 1e-9);
        let coma = with(Aberrations {
            seidel: Seidel {
                coma_m: 0.5e-6,
                ..Seidel::default()
            },
            ..Aberrations::default()
        });
        assert!(coma.third_along(&radial).abs() > 0.05);
        let clipped = with(Aberrations {
            vignette: Some(Vignette {
                radius: 1.0,
                shift_per_tan: 1.0,
            }),
            ..Aberrations::default()
        });
        assert!(clipped.transmitted < 0.9 && clipped.centroid_px.y.abs() > 0.05);
    }

    #[test]
    fn a_patch_of_a_uniform_plane_is_uniform_and_an_edge_stays_put() {
        let optics = optics([-0.0873, 0.0]);
        let lens = RealLens {
            optics: &optics,
            aberrations: Aberrations::default(),
        };
        let rule = PupilRule::new(2048);
        let plane = Isometry3::translation(0.0, 0.0, 0.13);
        let chief = lens.chief_pixel(&Point3::new(0.0, 0.0, 0.13)).unwrap();
        let origin = [chief.x.round() as i64 - 8, chief.y.round() as i64 - 8];
        let flat = lens
            .patch(
                &plane,
                [0.0, 0.0],
                0.002,
                &|_| 0.7,
                &rule,
                0.2,
                origin,
                [16, 16],
            )
            .unwrap();
        assert!(flat.values.iter().all(|v| (v - 0.7).abs() < 1e-3));
        // A straight edge through the point, blurred: the half level stays at its projection.
        let edge = lens
            .patch(
                &plane,
                [0.0, 0.0],
                0.002,
                &|p| if p[0] > 0.0 { 1.0 } else { 0.0 },
                &rule,
                0.2,
                origin,
                [16, 16],
            )
            .unwrap();
        let row: Vec<f64> = (0..16).map(|i| edge.at(i, 8)).collect();
        let k = row
            .windows(2)
            .position(|w| (w[0] - 0.5) * (w[1] - 0.5) <= 0.0)
            .unwrap();
        let cross = k as f64 + (0.5 - row[k]) / (row[k + 1] - row[k]) + origin[0] as f64;
        assert!((cross - chief.x).abs() < 0.02, "{cross} vs {}", chief.x);
    }
}
