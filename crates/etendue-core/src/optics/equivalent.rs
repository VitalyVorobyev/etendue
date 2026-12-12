//! The physical optics of a calibrated camera (P24d): the thin lens whose [`PhysicalCamera`] has
//! a calibration's pinhole, for what needs the camera equation of a camera known only by its
//! calibration (`etendue real replay`'s photometric render).
//!
//! A calibration gives the focal lengths in pixels about its centre of projection, which is the
//! entrance pupil (ADR 0008, Gotcha 4); it does not give the lens. The lens chosen is the simplest
//! that reproduces the pinhole: a thin lens (`g = 0`) with its entrance pupil at its principal
//! plane (`e = 0`, so `m_p = 1`). Then the model tilt is the physical one and the untilted focal
//! length is `fx = fy = v0 / pitch` (module docs of [`crate::optics::camera`]), so the image
//! distance is `v0 = f_px · pitch` with `f_px = √(fx · fy)`, the geometric mean of the
//! calibration's focal lengths (they differ by its pixel aspect, which a physical camera with
//! square pixels does not have). With the focus distance `D` from the image plane, the object
//! distance is `d = D − v0` and the focal length `f = v0 · d / (v0 + d)`.

use etendue_optics::{FocusReference, physical_tilt_from_model};
use etendue_scene::{Focusing, LensOptics, OpticsSpec, SensorOptics};
use vision_calibration_core::{CameraParams, SensorParams};

use super::camera::{CameraOptics, Lens, PhysicalCamera};
use crate::{Error, Result};

/// The thin-lens optics whose physical camera has the pinhole of `calibrated` (its geometric-mean
/// focal length, its principal point and distortion, and its Scheimpflug tilt), behind pixels of
/// `pixel_pitch_m`, at `f_number`, focused at `focus_distance_m` from the image plane (module
/// docs).
///
/// # Errors
///
/// A focus distance not beyond the image distance (`D ≤ v0`), non-positive or non-finite inputs,
/// or optics whose physical camera does not reproduce the calibration's focal length and tilt.
pub fn thin_lens_optics(
    calibrated: &CameraParams,
    pixel_pitch_m: f64,
    f_number: f64,
    focus_distance_m: f64,
) -> Result<OpticsSpec> {
    let invalid = |reason: String| Err(Error::InvalidInput { reason });
    let k = &calibrated.intrinsics;
    let f_px = (k.fx * k.fy).sqrt();
    for (name, v) in [
        ("focal length (px)", f_px),
        ("pixel pitch", pixel_pitch_m),
        ("f-number", f_number),
        ("focus distance", focus_distance_m),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return invalid(format!("{name} must be finite and positive, got {v}"));
        }
    }
    let v0 = f_px * pixel_pitch_m;
    let d = focus_distance_m - v0;
    if d <= 0.0 {
        return invalid(format!(
            "a focus distance of {focus_distance_m} m is inside the image distance {v0} m"
        ));
    }
    let focal_length_m = v0 * d / (v0 + d);
    let tilt_rad = match &calibrated.sensor {
        SensorParams::Scheimpflug { params } => [params.tilt_x, params.tilt_y],
        _ => [0.0, 0.0],
    };
    let optics = OpticsSpec {
        sensor: SensorOptics {
            name: None,
            pixel_pitch_m,
        },
        lens: LensOptics {
            name: None,
            focal_length_m,
            f_number,
            principal_gap_m: 0.0,
            entrance_pupil_m: 0.0,
            focusing: Focusing::Unit,
        },
        focus_distance_m,
        tilt_rad,
    };
    check(&optics, calibrated, f_px)?;
    Ok(optics)
}

/// The optics that blur a calibrated camera (P25b): a lens of pupil magnification
/// `pupil_magnification` at `f_number`, focused `focus_distance_m` from `focus_reference`, behind
/// pixels of `pixel_pitch_m`, whose chief rays have the calibration's scale and tilt.
///
/// The camera keeps projecting with its calibration; these optics give only its blur. The lens is
/// thin (`g = 0`) with its entrance pupil at `e = f (1 − 1/m_p)`. Its focal length is the one
/// whose untilted pinhole has the calibration's geometric-mean focal length
/// `√(fx · fy)` at that focus: `L′ / (m_p · pitch)` with `L′` the exit pupil's distance from the
/// sensor (`PhysicalCamera`'s module docs), solved by bisection (it grows with `f`). The sensor's
/// physical tilt is the calibration's model tilt through
/// [`physical_tilt_from_model`]; behind `m_p ≠ 1` a tilt changes the focal length along its axis
/// by `cos τ′ / cos τ` (1.2 % at a model tilt of 15° and `m_p = 2`), which the blur's scale
/// inherits. With `m_p = 1` and the focus from the datum this is [`thin_lens_optics`].
///
/// # Errors
///
/// Non-positive or non-finite inputs, a tilt the conversion refuses, or a focus no lens of this
/// pinhole reaches.
pub fn blur_optics(
    calibrated: &CameraParams,
    pixel_pitch_m: f64,
    f_number: f64,
    pupil_magnification: f64,
    focus_distance_m: f64,
    focus_reference: FocusReference,
) -> Result<OpticsSpec> {
    let invalid = |reason: String| Error::InvalidInput { reason };
    let k = &calibrated.intrinsics;
    let f_px = (k.fx * k.fy).sqrt();
    for (name, v) in [
        ("focal length (px)", f_px),
        ("pixel pitch", pixel_pitch_m),
        ("f-number", f_number),
        ("pupil magnification", pupil_magnification),
        ("focus distance", focus_distance_m),
    ] {
        if !(v.is_finite() && v > 0.0) {
            return Err(invalid(format!(
                "{name} must be finite and positive, got {v}"
            )));
        }
    }
    let model_tilt = match &calibrated.sensor {
        SensorParams::Scheimpflug { params } => [params.tilt_x, params.tilt_y],
        _ => [0.0, 0.0],
    };
    let tilt_rad = physical_tilt_from_model(model_tilt, pupil_magnification)?;
    let m_p = pupil_magnification;
    let lens = |f: f64| Lens::new(f, f_number).with_pupil_magnification(m_p);
    // The untilted pinhole's focal length (px) of focal length `f`; `None` where the focus is out
    // of the lens's reach.
    let scale = |f: f64| -> Option<(f64, f64)> {
        let lens = lens(f);
        let datum = lens
            .datum_focus_distance_m(focus_reference, focus_distance_m)
            .ok()?;
        let optics = CameraOptics::new(lens, pixel_pitch_m, datum, [0.0, 0.0], [0.0, 0.0]).ok()?;
        Some((
            optics.cardinal_points().exit_pupil / (m_p * pixel_pitch_m),
            datum,
        ))
    };
    // L′ = v0 + f (m_p − 1) lies in [f m_p, f (m_p + 1)]: f is in [v / (m_p + 1), v / m_p].
    let v = f_px * pixel_pitch_m * m_p;
    let (mut lo, mut hi) = (v / (m_p + 1.0), v / m_p);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        match scale(mid) {
            Some((s, _)) if s < f_px => lo = mid,
            _ => hi = mid,
        }
        if hi - lo <= 4.0 * f64::EPSILON * hi {
            break;
        }
    }
    let f = 0.5 * (lo + hi);
    let Some((s, datum)) = scale(f) else {
        return Err(invalid(format!(
            "no lens of m_p = {m_p} at f/{f_number} gives {f_px} px focused {focus_distance_m} m \
             from the {focus_reference:?}"
        )));
    };
    if (s - f_px).abs() > 1e-9 * f_px {
        return Err(Error::Numerical(format!(
            "the blur optics give {s} px for a calibration of {f_px} px"
        )));
    }
    let lens = lens(f);
    Ok(OpticsSpec {
        sensor: SensorOptics {
            name: None,
            pixel_pitch_m,
        },
        lens: LensOptics {
            name: None,
            focal_length_m: f,
            f_number,
            principal_gap_m: 0.0,
            entrance_pupil_m: lens.entrance_pupil_m,
            focusing: Focusing::Unit,
        },
        focus_distance_m: datum,
        tilt_rad,
    })
}

/// The physical camera of `optics` must give the focal length `f_px` and the calibration's tilt.
fn check(optics: &OpticsSpec, calibrated: &CameraParams, f_px: f64) -> Result<()> {
    let camera = PhysicalCamera::new(
        crate::from_scene::lens(optics),
        optics.sensor.pixel_pitch_m,
        optics.focus_distance_m,
        optics.tilt_rad,
        calibrated,
    )?;
    let derived = camera.pinhole();
    let [fx, fy] = [derived.intrinsics.fx, derived.intrinsics.fy];
    let tilt = match &derived.sensor {
        SensorParams::Scheimpflug { params } => [params.tilt_x, params.tilt_y],
        _ => [0.0, 0.0],
    };
    let close = |a: f64, b: f64, tol: f64| (a - b).abs() <= tol;
    if !(close(fx, f_px, 1e-9 * f_px)
        && close(fy, f_px, 1e-9 * f_px)
        && close(tilt[0], optics.tilt_rad[0], 1e-9)
        && close(tilt[1], optics.tilt_rad[1], 1e-9))
    {
        return Err(Error::Numerical(format!(
            "the thin lens gives fx {fx}, fy {fy}, tilt {tilt:?} for {f_px} px and tilt {:?}",
            optics.tilt_rad
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::from_scene::physical_camera;
    use vision_calibration_core::{
        BrownConrady5, DistortionParams, FxFyCxCy, ProjectionParams, ScheimpflugParams,
    };

    fn calibrated(fx: f64, fy: f64, tilt: [f64; 2]) -> CameraParams {
        CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::BrownConrady5 {
                params: BrownConrady5 {
                    k1: -0.1,
                    k2: 0.02,
                    p1: 1e-4,
                    p2: -2e-4,
                    ..BrownConrady5::default()
                },
            },
            if tilt == [0.0, 0.0] {
                SensorParams::Identity
            } else {
                SensorParams::Scheimpflug {
                    params: ScheimpflugParams {
                        tilt_x: tilt[0],
                        tilt_y: tilt[1],
                    },
                }
            },
            FxFyCxCy {
                fx,
                fy,
                cx: 320.5,
                cy: 240.25,
            },
        )
    }

    #[test]
    fn blur_optics_reproduce_the_calibrations_scale_and_tilt() {
        use crate::from_scene::camera_optics;
        use crate::optics::model_tilt_from_physical;
        let cal = calibrated(2402.0, 2398.0, [0.02, 0.0]);
        // m_p = 1 from the datum is the thin lens.
        let thin = thin_lens_optics(&cal, 3.45e-6, 4.0, 0.6).unwrap();
        let same = blur_optics(&cal, 3.45e-6, 4.0, 1.0, 0.6, FocusReference::Datum).unwrap();
        assert!((same.lens.focal_length_m - thin.lens.focal_length_m).abs() < 1e-15);
        assert_eq!(same.focus_distance_m, 0.6);
        // A pupil magnification of 2, focused 0.5 m from the entrance pupil: the scale untilted
        // is the calibration's, the tilt converts back, the focus is where it was asked.
        let spec =
            blur_optics(&cal, 3.45e-6, 4.0, 2.0, 0.5, FocusReference::EntrancePupil).unwrap();
        let optics = camera_optics(&spec, [320.5, 240.25]).unwrap();
        assert!((optics.pupil_magnification() - 2.0).abs() < 1e-12);
        let model = model_tilt_from_physical(spec.tilt_rad, 2.0).unwrap();
        assert!((model[0] - 0.02).abs() < 1e-12 && model[1].abs() < 1e-12);
        assert!((optics.focus_distance_from_m(FocusReference::EntrancePupil) - 0.5).abs() < 1e-12);
        let mut untilted = spec.clone();
        untilted.tilt_rad = [0.0, 0.0];
        let flat = camera_optics(&untilted, [320.5, 240.25]).unwrap();
        let f_px = flat.cardinal_points().exit_pupil / (2.0 * 3.45e-6);
        assert!((f_px - (2402.0_f64 * 2398.0).sqrt()).abs() < 1e-9 * f_px);
        assert!(blur_optics(&cal, 3.45e-6, 4.0, -1.0, 0.5, FocusReference::Datum).is_err());
    }

    #[test]
    fn a_calibrated_pinhole_with_an_aspect_and_a_tilt_has_a_thin_lens() {
        // A pixel aspect and a Scheimpflug tilt, round values.
        let params = calibrated(1200.0, 1200.0 * (1.0 + 3e-4), [0.03, -0.01]);
        let optics = thin_lens_optics(&params, 5e-6, 4.0, 0.45).unwrap();
        let f_px = (params.intrinsics.fx * params.intrinsics.fy).sqrt();
        let v0 = f_px * 5e-6;
        let d = 0.45 - v0;
        assert!((optics.lens.focal_length_m - v0 * d / (v0 + d)).abs() < 1e-15);
        assert_eq!(optics.tilt_rad, [0.03, -0.01]);
        // The photometric sensor builds its camera the same way and keeps the principal point.
        let camera = physical_camera(&optics, &params).unwrap();
        assert_eq!(camera.optics().principal_point(), [320.5, 240.25]);
        assert!((camera.optics().image_distance_m() - v0).abs() < 1e-15);
    }

    #[test]
    fn an_untilted_camera_and_bad_inputs() {
        let params = calibrated(2000.0, 2000.5, [0.0, 0.0]);
        assert_eq!(
            thin_lens_optics(&params, 5.5e-6, 8.0, 1.2)
                .unwrap()
                .tilt_rad,
            [0.0, 0.0]
        );
        // Focused inside the image distance (11 mm).
        assert!(thin_lens_optics(&params, 5.5e-6, 8.0, 0.01).is_err());
        assert!(thin_lens_optics(&params, 0.0, 8.0, 1.2).is_err());
        assert!(thin_lens_optics(&params, 5.5e-6, f64::NAN, 1.2).is_err());
    }
}
