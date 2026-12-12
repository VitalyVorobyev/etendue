//! The geometric defocus footprint of a point: the second moments of its ray density on the
//! (tilted) sensor, in closed form.

use nalgebra::{Matrix2, Point3, Vector2, Vector3};

use crate::error::invalid;
use crate::pupil::{PupilWeighting, Weight};
use crate::{CameraOptics, Result};

/// The geometric defocus footprint of a point on the sensor, in pixels: the moments of the
/// density of its rays (docs below). Pixel axes: `u` right, `v` down.
///
/// # The footprint
///
/// Every ray from an object point X that passes the entrance pupil leaves the exit pupil E′ and
/// passes through X's image X′ (the lens is ideal: a collineation). A uniformly filled entrance
/// pupil maps to a uniformly filled exit pupil, a disc of radius `ρ = m_p · f / (2N)` about E′
/// in the plane `z = z_E′`. The footprint is that disc projected from X′ onto the sensor plane
/// `n · Q = 0`. With `w = ρ (α, β, 0)` a point of the disc (`u = (α, β)` uniform in the unit
/// disc), the ray through `E′ + w` meets the sensor at (the exit pupil is the entrance pupil's
/// upright image, so the same ray entered at `E + ρ_E u`, `ρ_E = f / (2N)`)
///
/// ```text
/// Q(u) − Q_c = (h / δ) · L w / (1 − γ · u),     L = I − D₀ nᵀ / δ,
/// D₀ = X′ − E′,   δ = n · D₀,   h = n · X′,   γ = ρ (n_x, n_y) / δ,
/// ```
///
/// where `Q_c = X′ − h D₀ / δ` is the chief ray's hit: the projection. Read out as pixels,
/// `Q(u) − Q_c` is `B u / (1 − γ · u)` with a 2×2 matrix `B`. Over the unit disc, with
/// `s = √(1 − |γ|²)`,
///
/// ```text
/// E[u / (1 − γ·u)]       = γ / (1 + s)²
/// E[u uᵀ / (1 − γ·u)²]   = (I + 2 γγᵀ / (s (1 + s))) / (1 + s)²
/// ```
///
/// (rotate γ onto the first axis; the marginal of `u₁` is `(2/π)√(1 − x²)`, and
/// `∫ √(1 − x²) / (1 − g x) dx = π (1 − √(1 − g²)) / g²` and its derivative give the rest). So
/// the centroid's offset from the chief ray is `B γ / (1 + s)²`, and the covariance is
/// `B (E[u uᵀ/(1 − γ·u)²] − m mᵀ) Bᵀ` with `m` the first moment.
///
/// With [`PupilWeighting::Uniform`] this is exact for an ideal lens whose entrance pupil is
/// uniformly filled and unvignetted, at any sensor tilt and pupil magnification: the far-field
/// limit, where every element of the pupil carries the same flux. A real object point near the
/// lens fills the pupil unevenly (a point source by solid angle, a surface also by its emission
/// angle); [`PupilWeighting`] names the weighting, and for the other weightings the same two
/// moments are taken under the weight, by a quadrature of the integrand above whose error is
/// bounded ([`PupilWeighting`]). Gate G25.1 checks every weighting against a
/// brute-force ray trace. The weighting moves the centroid at first order and σ only at second.
///
/// The footprint's zero locus is the plane of best focus (`h = 0`), and the centroid's offset
/// changes sign across it. `|γ|` is at most `sin θ / (2 N_w)`-ish (θ the sensor's tilt); the
/// model refuses `|γ| ≥ 1` (`> 1/2` when weighted), an image so close to the exit pupil that the
/// pupil nearly straddles the plane through it parallel to the sensor.
///
/// Without tilt `γ = 0` and the uniform footprint is a disc of diameter
/// `c = m_p (f/N) |h| / |δ|`, whose second-moment σ is `c / 4`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[non_exhaustive]
pub struct DefocusFootprint {
    /// The footprint's centroid minus where the chief ray meets the sensor (the projection), px.
    pub centroid_offset_px: Vector2<f64>,
    /// The covariance of the ray density about its centroid, px². It is the second moment of
    /// the geometric blur, without diffraction or the pixel (see [`crate::BlurBudget`]).
    pub covariance_px2: Matrix2<f64>,
}

impl DefocusFootprint {
    /// The footprint's σ as calibration-rs's `PointBlur::sigma_px` defines it,
    /// `√(tr Σ / 2)` (px). For a uniform disc of diameter `c` it is `c / 4`.
    #[must_use]
    pub fn sigma_px(&self) -> f64 {
        (self.covariance_px2.trace() / 2.0).sqrt()
    }

    /// The diameter of the uniform disc with the same σ, `4 σ` (px): the circle of confusion.
    #[must_use]
    pub fn equivalent_diameter_px(&self) -> f64 {
        4.0 * self.sigma_px()
    }
}

/// The footprint in the sensor plane's physical axes (m, m²): its centroid offset along the
/// sensor's `x` and `y` axes, and its covariance.
pub(crate) struct Footprint {
    pub centroid: Vector2<f64>,
    pub covariance: Matrix2<f64>,
}

impl CameraOptics {
    /// The geometric defocus footprint of a point given in the mechanical frame, with its
    /// entrance pupil filled as `weighting` says ([`DefocusFootprint`], [`PupilWeighting`]).
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a point at or inside the front focal plane (no real
    /// image), or one whose image is so close to the exit pupil that the pupil straddles the
    /// plane through the image parallel to the sensor; for a weighted pupil, a point within four
    /// pupil radii of the entrance pupil, or a Lambertian surface the pupil is not wholly in
    /// front of.
    pub fn defocus_footprint(
        &self,
        point: &Point3<f64>,
        weighting: &PupilWeighting,
    ) -> Result<DefocusFootprint> {
        let m = self.footprint(point, weighting)?;
        // Pixels grow against the sensor's physical axes; the sign flips the centroid only.
        let pitch = self.pixel_pitch_m();
        Ok(DefocusFootprint {
            centroid_offset_px: -m.centroid / pitch,
            covariance_px2: m.covariance / (pitch * pitch),
        })
    }

    pub(crate) fn footprint(
        &self,
        point: &Point3<f64>,
        weighting: &PupilWeighting,
    ) -> Result<Footprint> {
        let f = self.lens().focal_length_m;
        let points = self.cardinal_points();
        if (point.z - points.front_principal).partial_cmp(&f) != Some(std::cmp::Ordering::Greater) {
            return Err(invalid(format!(
                "a point at z = {} m forms no real image (front focal plane at {} m)",
                point.z, points.front_focal
            )));
        }
        let image = self.image_of(point)?;
        let sensor = self.sensor_plane();
        let n = &sensor.normal;
        let d0 = Vector3::new(image.x, image.y, image.z - points.exit_pupil);
        let delta = n.dot(&d0);
        let h = n.dot(&image.coords);
        let rho = self.exit_pupil_diameter_m() / 2.0;
        let gamma = Vector2::new(n.x, n.y) * (rho / delta);
        let g2 = gamma.norm_squared();
        if g2.partial_cmp(&1.0) != Some(std::cmp::Ordering::Less) {
            return Err(invalid(format!(
                "the image of z = {} m lies too close to the exit pupil for a footprint",
                point.z
            )));
        }
        let weight = Weight::new(
            weighting,
            point,
            points.entrance_pupil,
            self.entrance_pupil_diameter_m() / 2.0,
        )?;
        if weight.is_some() && g2 > 0.25 {
            return Err(invalid(format!(
                "the image of z = {} m lies too close to the exit pupil for a weighted footprint",
                point.z
            )));
        }
        // The pupil's two in-plane directions through L, in the sensor's axes, scaled by h ρ / δ.
        let k = h * rho / delta;
        let c0 = Vector3::x() - d0 * (n.x / delta);
        let c1 = Vector3::y() - d0 * (n.y / delta);
        let b = Matrix2::new(
            sensor.x_axis.dot(&c0),
            sensor.x_axis.dot(&c1),
            sensor.y_axis.dot(&c0),
            sensor.y_axis.dot(&c1),
        ) * k;
        let (first, second) = match weight {
            None => {
                let s = (1.0 - g2).sqrt();
                let a = 1.0 / ((1.0 + s) * (1.0 + s));
                let first = gamma * a;
                let second =
                    (Matrix2::identity() + gamma * gamma.transpose() * (2.0 / (s * (1.0 + s)))) * a;
                (first, second)
            }
            Some(weight) => weight.moments(&gamma),
        };
        let second = second - first * first.transpose();
        Ok(Footprint {
            centroid: b * first,
            covariance: b * second * b.transpose(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Lens;

    const UNIFORM: PupilWeighting = PupilWeighting::Uniform;

    /// A 25 mm lens at f/`n` whose pupil magnification is `mp`, focused at 0.3 m.
    fn optics(n: f64, mp: f64, tilt: [f64; 2]) -> CameraOptics {
        let lens = Lens::new(0.025, n)
            .with_principal_gap_m(0.004)
            .with_pupil_magnification(mp);
        CameraOptics::new(lens, 5e-6, 0.3, tilt, [640.0, 480.0]).expect("valid optics")
    }

    #[test]
    fn an_untilted_footprint_is_a_uniform_disc_about_the_chief_ray() {
        for mp in [0.5, 1.0, 2.3] {
            let cam = optics(4.0, mp, [0.0, 0.0]);
            for p in [
                Point3::new(0.0, 0.0, 0.2),
                Point3::new(0.03, -0.02, 0.25),
                Point3::new(-0.1, 0.05, 0.5),
            ] {
                let image = cam.image_of(&p).unwrap();
                let exit = cam.cardinal_points().exit_pupil;
                let c = cam.exit_pupil_diameter_m() * image.z.abs()
                    / (exit - image.z).abs()
                    / cam.pixel_pitch_m();
                let fp = cam.defocus_footprint(&p, &UNIFORM).unwrap();
                let disc = Matrix2::identity() * (c * c / 16.0);
                assert!(
                    (fp.covariance_px2 - disc).norm() <= 1e-12 * c * c,
                    "{fp:?} vs {c}"
                );
                assert_eq!(fp.centroid_offset_px, Vector2::zeros());
                assert!((fp.equivalent_diameter_px() - c).abs() <= 1e-12 * c);
            }
        }
    }

    #[test]
    fn a_compound_tilt_behind_unequal_pupils_has_a_footprint() {
        // Sharp on the plane of best focus; the centroid's offset flips sign across it.
        for mp in [0.5, 2.3] {
            let cam = optics(2.8, mp, [0.2, -0.12]);
            let focus = cam.plane_of_best_focus();
            let u = focus.normal.cross(&Vector3::x()).normalize();
            let v = focus.normal.cross(&u);
            for (a, b) in [(0.0, 0.0), (0.04, -0.02), (-0.05, 0.06)] {
                let on = focus.point + a * u + b * v;
                let fp = cam.defocus_footprint(&on, &UNIFORM).unwrap();
                assert!(
                    fp.sigma_px() < 1e-9,
                    "σ {} on the focus plane",
                    fp.sigma_px()
                );
                let near = cam
                    .defocus_footprint(&(on - 0.03 * focus.normal), &UNIFORM)
                    .unwrap();
                let far = cam
                    .defocus_footprint(&(on + 0.03 * focus.normal), &UNIFORM)
                    .unwrap();
                assert!(near.sigma_px() > 1.0 && far.sigma_px() > 1.0);
                assert!(near.centroid_offset_px.dot(&far.centroid_offset_px) < 0.0);
            }
        }
    }

    #[test]
    fn the_plane_of_best_focus_is_the_sensors_conjugate() {
        for (mp, tilt) in [(1.0, [0.0, 0.0]), (2.3, [0.26, 0.0]), (0.5, [-0.1, 0.26])] {
            let cam = optics(4.0, mp, tilt);
            let focus = cam.plane_of_best_focus();
            assert!((focus.normal.norm() - 1.0).abs() < 1e-15 && focus.normal.z > 0.0);
            assert!((focus.point.z - cam.focus_distance_m()).abs() < 1e-15);
            for pixel in [[0.0, 0.0], [1280.0, 0.0], [300.0, 960.0], [1280.0, 960.0]] {
                let on_sensor = cam.sensor_point(&nalgebra::Point2::from(pixel));
                let object = cam.object_of(&on_sensor).unwrap();
                let off = focus.signed_distance(&object);
                assert!(off.abs() < 1e-14, "{off} m off the plane at {pixel:?}");
            }
        }
    }

    #[test]
    fn an_image_at_the_exit_pupil_is_refused() {
        // Inside the front focal plane, and an image at the exit pupil's plane.
        let cam = optics(1.0, 1.0, [0.26, 0.0]);
        let front = cam.cardinal_points().front_focal;
        assert!(
            cam.defocus_footprint(&Point3::new(0.0, 0.0, front), &UNIFORM)
                .is_err()
        );
        let exit = cam.cardinal_points().exit_pupil;
        let object = cam.object_of(&Point3::new(0.0, 0.0, exit)).unwrap();
        assert!(cam.defocus_footprint(&object, &UNIFORM).is_err());
    }
}
