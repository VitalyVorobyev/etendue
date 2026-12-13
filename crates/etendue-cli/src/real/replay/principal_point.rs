//! The hand-eye rotation a principal-point error implies, and the hand-eye with it removed. Gate
//! G24.4's closure criterion (ii) judges the hand-eye rotation this way
//! (`docs/measurements/g24_4_replay_closure.md`).
//!
//! **Frames and signs.** A camera frame is calibration-rs's (+Z forward, +X right, +Y down). The
//! rig's frame is its *reference camera*'s: the camera whose `cam_se3_rig` in the truth is the
//! identity ([`reference_camera`]; a single camera is its own rig). A camera whose principal point
//! is estimated `δc = c_estimate − c_truth` (px) off its truth keeps every direction near its axis
//! at the truth's pixel if its frame is turned by the small rotation
//!
//! ```text
//! ω = (δc_y / f_y, −δc_x / f_x, 0) rad,   cam_estimate_R_cam_truth ≈ exp([ω]×)
//! ```
//!
//! A point at normalised `(x, y)` in the true camera is at `(x + ω_y, y − ω_x)` in the turned one,
//! so `u = f_x x + c_x` and `v = f_y y + c_y` do not move. A calibration that misplaces the
//! reference camera's principal point turns the rig's frame by ω, and the hand-eye takes the turn:
//! `rig_estimate_R_rig_truth ≈ exp([ω]×)`. [`without_rotation`] composes its inverse onto the
//! estimated hand-eye: eye-to-hand `rig_se3_base ← exp(−[ω]×) · rig_se3_base`, eye-in-hand
//! `gripper_se3_rig ← gripper_se3_rig · exp([ω]×)`. The turn is about the rig's origin (the
//! reference camera's centre), so it moves eye-to-hand's translation (the rotation times the lever
//! arm) and leaves eye-in-hand's.
//!
//! **A first-order correction.** The equivalence holds to first order in δc/f and near the axis:
//! off it the turn also moves a point by about `f ω x²`, which a principal-point shift does not.
//! What is left once ω is removed is the hand-eye rotation error the reference camera's principal
//! point does not explain, to that order.

use etendue_synth::dataset::GtHandeye;
use nalgebra::{Isometry3, UnitQuaternion, Vector3};

/// How close to the identity the reference camera's `cam_se3_rig` is: radians, metres.
const IDENTITY_TOLERANCE: f64 = 1e-9;

/// The rotation ω (a rotation vector, rad) that a principal-point error `delta_c_px`
/// (`[cx, cy]`, estimate − truth) implies for a camera of focal lengths `f_px` (`[fx, fy]`): the
/// module's convention, `cam_estimate_R_cam_truth ≈ exp([ω]×)`.
#[must_use]
pub(crate) fn principal_point_rotation(delta_c_px: [f64; 2], f_px: [f64; 2]) -> Vector3<f64> {
    Vector3::new(delta_c_px[1] / f_px[1], -delta_c_px[0] / f_px[0], 0.0)
}

/// The rig's reference camera: the index of the first `cam_se3_rig` (the truth's, in camera order)
/// that is the identity, within 1e-9 rad and 1e-9 m. `None`: no camera's frame is the rig's.
pub(crate) fn reference_camera<'a>(
    cam_se3_rig: impl IntoIterator<Item = &'a Isometry3<f64>>,
) -> Option<usize> {
    cam_se3_rig.into_iter().position(|x| {
        x.rotation.angle() <= IDENTITY_TOLERANCE
            && x.translation.vector.norm() <= IDENTITY_TOLERANCE
    })
}

/// `handeye` (an estimate) with its rig turned back by ω ([`principal_point_rotation`] of the
/// reference camera): eye-to-hand `exp(−[ω]×) · rig_se3_base`, eye-in-hand
/// `gripper_se3_rig · exp([ω]×)`. The target's pose is kept: a turn of the rig does not move it.
#[must_use]
pub(crate) fn without_rotation(handeye: &GtHandeye, omega: &Vector3<f64>) -> GtHandeye {
    let turn = Isometry3::from_parts(
        nalgebra::Translation3::identity(),
        UnitQuaternion::from_scaled_axis(*omega),
    );
    let mut out = handeye.clone();
    match &mut out {
        GtHandeye::EyeInHand {
            gripper_se3_rig, ..
        } => *gripper_se3_rig *= turn,
        GtHandeye::EyeToHand { rig_se3_base, .. } => *rig_se3_base = turn.inverse() * *rig_se3_base,
    }
    out
}

#[cfg(test)]
mod tests {
    use nalgebra::{Point3, Translation3};

    use super::*;
    use crate::calibrate::difference;

    const F: [f64; 2] = [2400.0, 2380.0];
    const C: [f64; 2] = [640.0, 512.0];
    const DELTA_C: [f64; 2] = [0.30, -0.20];

    fn project(cam_se3_point: &Point3<f64>, c: [f64; 2]) -> [f64; 2] {
        let p = cam_se3_point;
        [F[0] * p.x / p.z + c[0], F[1] * p.y / p.z + c[1]]
    }

    fn turn(omega: Vector3<f64>) -> Isometry3<f64> {
        Isometry3::from_parts(
            Translation3::identity(),
            UnitQuaternion::from_scaled_axis(omega),
        )
    }

    /// A camera with its principal point `δc` off and its frame turned by ω sees points near its
    /// axis at the true camera's pixels, to first order; without the turn they are `δc` off.
    #[test]
    fn a_principal_point_error_is_a_turn_of_the_camera() {
        let omega = principal_point_rotation(DELTA_C, F);
        let estimate_se3_truth = turn(omega);
        let c_estimate = [C[0] + DELTA_C[0], C[1] + DELTA_C[1]];
        let shift = DELTA_C[0].hypot(DELTA_C[1]);
        // Field angles up to 0.02 rad at 0.5 m.
        for i in -2..=2 {
            for j in -2..=2 {
                let p = Point3::new(0.005 * f64::from(i), 0.005 * f64::from(j), 0.5);
                let truth = project(&p, C);
                let turned = project(&(estimate_se3_truth * p), c_estimate);
                let unturned = project(&p, c_estimate);
                let d = |a: [f64; 2]| (a[0] - truth[0]).hypot(a[1] - truth[1]);
                // First order: what is left is about f ω x² (x ≤ 0.02 rad), ≪ δc.
                assert!(d(turned) < 2e-3 * shift, "{} px", d(turned));
                assert!((d(unturned) - shift).abs() < 1e-12);
            }
        }
    }

    /// A hand-eye error made of the principal point's turn ω and another small rotation η: the
    /// turn removed, the error is η's, eye-to-hand (the translation then η times the lever arm)
    /// and eye-in-hand (the translation untouched).
    #[test]
    fn the_principal_point_turn_is_removed_from_the_hand_eye() {
        let omega = principal_point_rotation(DELTA_C, F);
        let eta = Vector3::new(1.5e-5, -0.8e-5, 2.0e-5);
        let rig_estimate_se3_rig_truth = turn(omega) * turn(eta);
        let truth_pose = Isometry3::from_parts(
            Translation3::new(0.12, -0.35, 0.21),
            UnitQuaternion::from_euler_angles(0.4, -1.1, 2.3),
        );
        let lever = truth_pose.translation.vector.norm();
        let target = Isometry3::translation(0.0, 0.0, 0.6);
        let eta_deg = eta.norm().to_degrees();
        let raw_deg = (omega + eta).norm().to_degrees();

        // Eye-to-hand: rig_se3_base.
        let rig_se3_base = |pose| GtHandeye::EyeToHand {
            robot: "real".into(),
            tcp_link: "tcp".into(),
            rig_se3_base: pose,
            gripper_se3_target: target,
        };
        let estimate = rig_se3_base(rig_estimate_se3_rig_truth * truth_pose);
        let GtHandeye::EyeToHand {
            rig_se3_base: e, ..
        } = &estimate
        else {
            unreachable!()
        };
        let (deg, _) = difference(e, &truth_pose);
        assert!((deg - raw_deg).abs() < 1e-3 * raw_deg);
        let GtHandeye::EyeToHand {
            rig_se3_base: fixed,
            gripper_se3_target,
            ..
        } = without_rotation(&estimate, &omega)
        else {
            unreachable!()
        };
        let (deg, mm) = difference(&fixed, &truth_pose);
        assert!((deg - eta_deg).abs() < 1e-9, "{deg} against {eta_deg}");
        let expected_mm =
            (turn(eta) * truth_pose).translation.vector - truth_pose.translation.vector;
        assert!((mm - 1e3 * expected_mm.norm()).abs() < 1e-9);
        assert!(mm < 1e3 * lever * eta.norm() * 1.0001);
        assert_eq!(gripper_se3_target, target);

        // Eye-in-hand: gripper_se3_rig.
        let gripper_se3_rig = |pose| GtHandeye::EyeInHand {
            robot: "real".into(),
            tcp_link: "tcp".into(),
            gripper_se3_rig: pose,
            base_se3_target: target,
        };
        let estimate = gripper_se3_rig(truth_pose * rig_estimate_se3_rig_truth.inverse());
        let GtHandeye::EyeInHand {
            gripper_se3_rig: fixed,
            ..
        } = without_rotation(&estimate, &omega)
        else {
            unreachable!()
        };
        let (deg, mm) = difference(&fixed, &truth_pose);
        assert!((deg - eta_deg).abs() < 1e-9, "{deg} against {eta_deg}");
        assert!(mm < 1e-9);
    }

    #[test]
    fn the_reference_camera_is_the_one_at_the_rigs_frame() {
        let other = Isometry3::translation(0.1, 0.0, 0.0);
        let id = Isometry3::identity();
        // A single camera is its own rig.
        assert_eq!(reference_camera(&[id]), Some(0));
        assert_eq!(reference_camera(&[id, other]), Some(0));
        assert_eq!(reference_camera(&[other, id, other]), Some(1));
        assert_eq!(
            reference_camera(&[other, turn(Vector3::new(0.0, 1e-6, 0.0))]),
            None
        );
    }
}
