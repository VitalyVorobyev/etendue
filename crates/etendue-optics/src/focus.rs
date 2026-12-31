//! Where a focus distance is measured from.

use crate::error::invalid;
use crate::{CameraOptics, Lens, Result};

/// Where a focus distance is measured from, along the lens axis toward the object.
///
/// [`crate::CameraOptics`] takes its focus distance `D` from the image-plane datum S, as a lens's
/// focus scale gives it. Thin-lens formulas, and simulators that place the in-focus plane by its
/// object distance, measure from the front principal plane H or from the entrance pupil E
/// instead. With the lens's conjugates `1/d + 1/v₀ = 1/f` (d from H, v₀ from H′), the three are
///
/// ```text
/// from H:    d
/// from E:    d − e                     (e = z_E − z_H)
/// from S:    D = d + g + v₀,   v₀ = f d / (d − f)
/// ```
///
/// [`Lens::datum_focus_distance_m`] turns either of the others into `D`, and
/// [`crate::CameraOptics::focus_distance_from_m`] gives a camera's focus in any of the three.
/// The conversions are exact (closed form). The first holds for magnifications below 1 (`d > 2f`):
/// `D` has two conjugate pairs, and the datum form takes the one with the image nearer the lens. The
/// second holds for any camera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(rename_all = "snake_case"))]
#[non_exhaustive]
pub enum FocusReference {
    /// The image-plane datum S, the mechanical frame's origin: a lens's focus scale.
    Datum,
    /// The front principal plane H: the thin-lens object distance `d`.
    FrontPrincipalPlane,
    /// The entrance pupil E, the pinhole's centre of projection.
    EntrancePupil,
}

impl Lens {
    /// The focus distance from the image-plane datum (as [`CameraOptics::new`] takes it) for an
    /// in-focus plane at `distance_m` from `reference` ([`FocusReference`]).
    ///
    /// # Errors
    ///
    /// [`crate::Error::InvalidInput`] for a non-finite distance or lens, a non-positive focal
    /// length, or an in-focus plane at or inside twice the focal length from H (magnification 1
    /// or more).
    pub fn datum_focus_distance_m(
        &self,
        reference: FocusReference,
        distance_m: f64,
    ) -> Result<f64> {
        let f = self.focal_length_m;
        let (g, e) = (self.principal_gap_m, self.entrance_pupil_m);
        if ![f, g, e, distance_m].iter().all(|x| x.is_finite()) || f <= 0.0 {
            return Err(invalid(format!(
                "a focus distance needs a finite distance and lens with a positive focal length, \
                 got {distance_m} m for {self:?}"
            )));
        }
        let d = match reference {
            FocusReference::Datum => return Ok(distance_m),
            FocusReference::FrontPrincipalPlane => distance_m,
            FocusReference::EntrancePupil => distance_m + e,
        };
        if d.partial_cmp(&(2.0 * f)) != Some(std::cmp::Ordering::Greater) {
            return Err(invalid(format!(
                "an in-focus plane {d} m from the front principal plane is at or inside 2f = {} m",
                2.0 * f
            )));
        }
        Ok(d + g + f * d / (d - f))
    }
}

impl CameraOptics {
    /// The distance from `reference` to the in-focus point on the axis (m; [`FocusReference`]).
    #[must_use]
    pub fn focus_distance_from_m(&self, reference: FocusReference) -> f64 {
        match reference {
            FocusReference::Datum => self.focus_distance_m(),
            FocusReference::FrontPrincipalPlane => self.object_distance_m(),
            FocusReference::EntrancePupil => {
                self.object_distance_m() - self.lens().entrance_pupil_m
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_references_agree_with_the_datum_form() {
        for (f, g, mp) in [(0.008, 0.0, 1.0), (0.025, 0.006, 2.3), (0.05, -0.01, 0.5)] {
            let lens = Lens::new(f, 4.0)
                .with_principal_gap_m(g)
                .with_pupil_magnification(mp);
            for d in [2.5 * f, 0.15, 0.4, 3.0] {
                for (reference, distance) in [
                    (FocusReference::FrontPrincipalPlane, d),
                    (FocusReference::EntrancePupil, d - lens.entrance_pupil_m),
                ] {
                    let datum = lens.datum_focus_distance_m(reference, distance).unwrap();
                    let cam =
                        CameraOptics::new(lens, 3.45e-6, datum, [0.0, 0.0], [0.0, 0.0]).unwrap();
                    let back = cam.focus_distance_from_m(reference);
                    assert!(
                        (back - distance).abs() <= 1e-13 * distance,
                        "{back} vs {distance}"
                    );
                    assert_eq!(cam.focus_distance_from_m(FocusReference::Datum), datum);
                    // The in-focus point images onto the datum.
                    let focus = cam.cardinal_points().front_principal + cam.object_distance_m();
                    let image = cam
                        .image_of(&nalgebra::Point3::new(0.0, 0.0, focus))
                        .unwrap();
                    assert!(image.z.abs() < 1e-14, "image {} m off the datum", image.z);
                }
            }
            assert_eq!(
                lens.datum_focus_distance_m(FocusReference::Datum, 0.3),
                Ok(0.3)
            );
            assert!(
                lens.datum_focus_distance_m(FocusReference::FrontPrincipalPlane, 2.0 * f)
                    .is_err()
            );
            assert!(
                lens.datum_focus_distance_m(FocusReference::EntrancePupil, f64::NAN)
                    .is_err()
            );
        }
    }
}
