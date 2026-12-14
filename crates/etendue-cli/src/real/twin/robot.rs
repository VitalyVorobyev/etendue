//! A calibration's robot poses: the recorded ones corrected as calibration-rs corrected them, and
//! each view's target in the observer's frame (the rig's, a single camera's own).
//!
//! calibration-rs refines each view's robot pose when its configuration asks (the default of its
//! hand-eye workflows) and exports the corrections `δ = [rx, ry, rz, tx, ty, tz]`, an se(3)
//! tangent in the gripper frame: the view's pose is `base_se3_gripper · exp(δ)`, `exp` the SE(3)
//! exponential (the rotation `Exp(ω)` and the translation `V(ω) v`). Its exported per-view target
//! poses are those of the corrected chain; a twin or a replay posed by the recorded poses is off by
//! the corrections.

use etendue_synth::dataset::GtHandeye;
use nalgebra::{Isometry3, Matrix3, Translation3, UnitQuaternion, Vector3};

/// `exp` of the se(3) tangent `[ω, v]`: the rotation `Exp(ω)` and the translation `V(ω) v`, as
/// calibration-rs's hand-eye optimiser applies a robot-pose correction (its series below 1e-4 rad,
/// where the closed form loses precision). It mirrors calibration-rs 1.2.0's crate-private
/// `se3_exp` (`vision-calibration-optim`, `factors::reprojection_model`), which it does not
/// export; its export states the deltas but not the corrected poses. Kept here until
/// calibration-rs exports either (PLAN, P25b open items).
fn se3_exp(xi: &[f64; 6]) -> Isometry3<f64> {
    let w = Vector3::new(xi[0], xi[1], xi[2]);
    let v = Vector3::new(xi[3], xi[4], xi[5]);
    let theta2 = w.norm_squared();
    let (b, c, rotation) = if theta2 <= 1e-8 {
        let q = nalgebra::Quaternion::from_parts(1.0 - theta2 / 8.0, w * (0.5 - theta2 / 48.0));
        (
            0.5 - theta2 / 24.0,
            1.0 / 6.0 - theta2 / 120.0,
            UnitQuaternion::new_normalize(q),
        )
    } else {
        let theta = theta2.sqrt();
        (
            (1.0 - theta.cos()) / theta2,
            (theta - theta.sin()) / (theta2 * theta),
            UnitQuaternion::from_scaled_axis(w),
        )
    };
    let hat = w.cross_matrix();
    let v_mat = Matrix3::identity() + hat * b + hat * hat * c;
    Isometry3::from_parts(Translation3::from(v_mat * v), rotation)
}

/// The recorded `base_se3_gripper` poses corrected by `deltas` (one per view; none, or fewer than
/// the poses, leave the rest as recorded).
#[must_use]
pub fn corrected(recorded: &[Isometry3<f64>], deltas: &[[f64; 6]]) -> Vec<Isometry3<f64>> {
    recorded
        .iter()
        .enumerate()
        .map(|(i, p)| deltas.get(i).map_or(*p, |d| p * se3_exp(d)))
        .collect()
}

/// Each view's target in the observer's frame (`rig_se3_target`; a single camera's
/// `cam_se3_target`) from the hand-eye and the views' `base_se3_gripper`.
#[must_use]
pub fn observer_se3_target(
    handeye: &GtHandeye,
    base_se3_gripper: &[Isometry3<f64>],
) -> Vec<Isometry3<f64>> {
    base_se3_gripper
        .iter()
        .map(|g| match handeye {
            GtHandeye::EyeInHand {
                gripper_se3_rig,
                base_se3_target,
                ..
            } => gripper_se3_rig.inverse() * g.inverse() * base_se3_target,
            GtHandeye::EyeToHand {
                rig_se3_base,
                gripper_se3_target,
                ..
            } => rig_se3_base * g * gripper_se3_target,
        })
        .collect()
}

/// The size of a pose correction: its rotation (rad) and translation (m).
#[must_use]
pub fn correction_size(recorded: &Isometry3<f64>, corrected: &Isometry3<f64>) -> [f64; 2] {
    let d = recorded.inverse() * corrected;
    [d.rotation.angle(), d.translation.vector.norm()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_exponential_is_continuous_and_a_zero_correction_changes_nothing() {
        let pose = Isometry3::from_parts(
            Translation3::new(0.4, -0.1, 0.7),
            UnitQuaternion::from_euler_angles(0.3, -0.2, 1.1),
        );
        assert_eq!(corrected(&[pose], &[[0.0; 6]])[0], pose);
        // Across the series' threshold the two forms agree.
        let near = |t: f64| se3_exp(&[t, -0.5 * t, 0.25 * t, 1e-3, -2e-3, 5e-4]);
        let (a, b) = (near(0.999e-4), near(1.001e-4));
        assert!((a.translation.vector - b.translation.vector).norm() < 1e-9);
        assert!(a.rotation.angle_to(&b.rotation) < 1e-6);
        // A pure rotation about z by θ moves a translation v along z by V(ω) v: v rotated half
        // way, scaled by sin(θ/2)/(θ/2).
        let t = 0.3;
        let e = se3_exp(&[0.0, 0.0, t, 1.0, 0.0, 0.0]);
        let s = (t / 2.0).sin() / (t / 2.0);
        let want = Vector3::new((t / 2.0).cos(), (t / 2.0).sin(), 0.0) * s;
        assert!((e.translation.vector - want).norm() < 1e-14);
        assert!((e.rotation.angle() - t).abs() < 1e-14);
    }

    #[test]
    fn the_observers_target_inverts_the_chain() {
        let p = |x: f64, a: f64| {
            Isometry3::from_parts(
                Translation3::new(x, 0.1, -0.2),
                UnitQuaternion::from_euler_angles(a, 0.1, -a),
            )
        };
        let (g, t, b) = (p(0.3, 0.2), p(-0.5, 1.0), p(0.05, -0.4));
        let eih = GtHandeye::EyeInHand {
            robot: "r".to_owned(),
            tcp_link: "tcp".to_owned(),
            gripper_se3_rig: b,
            base_se3_target: t,
        };
        let r = observer_se3_target(&eih, &[g])[0];
        // The target seen from the rig, through the rig's pose in the base.
        assert!(((g * b * r).to_homogeneous() - t.to_homogeneous()).norm() < 1e-12);
        let eth = GtHandeye::EyeToHand {
            robot: "r".to_owned(),
            tcp_link: "tcp".to_owned(),
            rig_se3_base: b,
            gripper_se3_target: t,
        };
        let r = observer_se3_target(&eth, &[g])[0];
        assert!(((b * g * t).to_homogeneous() - r.to_homogeneous()).norm() < 1e-12);
        let [rot, trans] = correction_size(&g, &(g * se3_exp(&[0.0, 0.0, 0.01, 0.0, 0.0, 0.0])));
        assert!((rot - 0.01).abs() < 1e-12 && trans < 1e-15);
    }
}
