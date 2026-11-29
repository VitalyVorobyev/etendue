//! URDF `<mimic>` joints: FK against a closed form, the Jacobian against its
//! analytic derivative and finite differences, IK round trips, and the models
//! that are refused (`tests/data/mimic_arm.urdf`).

mod common;

use approx::assert_relative_eq;
use common::{Rng, data_dir, pose_distance};
use etendue_kinematics::{Error, IkOptions, RobotModel};
use etendue_scene::RobotManifest;
use nalgebra::{Isometry3, Translation3, UnitQuaternion, Vector3};

/// The closed form and the model walk the same rotations in a different
/// order; far below gate G1.1 (1e-9).
const TOL: f64 = 1e-12;

fn manifest(joints: &[(&str, f64, f64)]) -> RobotManifest {
    serde_json::from_value(serde_json::json!({
        "version": 1, "id": "mimic_arm", "name": "mimic arm", "urdf": "mimic_arm.urdf",
        "base_link": "base", "tcp_link": "tcp",
        "joints": joints.iter().map(|(n, lo, hi)| serde_json::json!({
            "name": n, "lower": lo, "upper": hi, "max_velocity": 1.0,
            "max_acceleration": 1.0, "limit_source": "test"
        })).collect::<Vec<_>>(),
        "visuals": [],
        "source": {"repository": "", "revision": "", "entry": "", "xacro_args": {}},
        "license": {"urdf": "MIT", "meshes": "NONE", "meshes_redistributable": true, "notes": ""}
    }))
    .unwrap()
}

fn urdf() -> String {
    std::fs::read_to_string(data_dir().join("mimic_arm.urdf")).unwrap()
}

fn model() -> RobotModel {
    RobotModel::from_urdf_str(&urdf(), &manifest(&[("j1", -3.0, 3.0), ("j3", 0.0, 0.2)])).unwrap()
}

/// In-plane angles of l1, l2 and l5 at `(q1, q3)`: `q_j2 = 0.5 q1 + 0.1`,
/// `q_j5 = −q_j2 + 0.2`.
fn angles(q1: f64) -> [f64; 3] {
    [q1, 1.5 * q1 + 0.1, q1 + 0.2]
}

/// The TCP in closed form: `q_j4 = 2 q3 + 0.01`, so the l2 segment is
/// `0.3 + 3 q3 + 0.01 + 0.2` long.
fn tcp_closed_form(q1: f64, q3: f64) -> Isometry3<f64> {
    let [t1, t2, t5] = angles(q1);
    let dir = |t: f64| Vector3::new(t.cos(), t.sin(), 0.0);
    let p =
        Vector3::new(0.0, 0.0, 0.5) + 0.4 * dir(t1) + (0.51 + 3.0 * q3) * dir(t2) + 0.1 * dir(t5);
    Isometry3::from_parts(
        Translation3::from(p),
        UnitQuaternion::from_euler_angles(0.0, 0.0, t5),
    )
}

#[test]
fn mimic_joints_are_not_degrees_of_freedom() {
    let model = model();
    assert_eq!(model.dof(), 2);
    let names: Vec<&str> = model
        .active_joints()
        .iter()
        .map(|j| j.name.as_str())
        .collect();
    assert_eq!(names, ["j1", "j3"]);
}

#[test]
fn fk_matches_the_closed_form() {
    let model = model();
    let mut rng = Rng::new(3);
    let mut worst: f64 = 0.0;
    for _ in 0..200 {
        let q = rng.q(&model, 0.0);
        let expected = tcp_closed_form(q[0], q[1]);
        for pose in [model.tcp_pose(&q), model.link_poses(&q)[model.tcp_link()]] {
            let (dt, dr) = pose_distance(&pose, &expected);
            worst = worst.max(dt).max(dr);
        }
    }
    println!("G23.3 mimic FK worst error {worst:e}");
    assert!(worst <= TOL, "worst FK error {worst:e}");
}

#[test]
fn off_path_mimics_follow_held_and_commanded_masters() {
    let model = model();
    let q = [0.7, 0.1];
    let poses = model.link_poses(&q);
    let tcp = poses[model.tcp_link()];
    let rel =
        |name: &str| (tcp.inverse() * poses[model.link_index(name).unwrap()]).to_homogeneous();
    // finger_a is held at zero, finger_b mimics it (−1 · 0 + 0.02).
    assert_relative_eq!(
        rel("finger_a"),
        Isometry3::identity().to_homogeneous(),
        epsilon = TOL
    );
    assert_relative_eq!(
        rel("finger_b"),
        Isometry3::translation(0.0, 0.02, 0.0).to_homogeneous(),
        epsilon = TOL
    );
    // finger_c mimics the commanded j1 (multiplier 1, offset 0 by default).
    assert_relative_eq!(
        rel("finger_c"),
        Isometry3::rotation(Vector3::z() * 0.7).to_homogeneous(),
        epsilon = TOL
    );
}

#[test]
fn jacobian_adds_mimics_to_their_masters_columns() {
    let model = model();
    let mut rng = Rng::new(5);
    for _ in 0..100 {
        let q = rng.q(&model, 0.0);
        let (pose, jac) = model.tcp_jacobian(&q);
        let (dt, dr) = pose_distance(&pose, &tcp_closed_form(q[0], q[1]));
        assert!(dt <= TOL && dr <= TOL);
        // ∂p/∂q1: each segment turns at its angle's rate (1, 1.5, 1);
        // ω = (1 + 0.5 − 0.5) ẑ. ∂p/∂q3 = 3 · dir(θ2) (j3 plus j4's 2×), ω = 0.
        let [t1, t2, t5] = angles(q[0]);
        let perp = |t: f64| Vector3::new(-t.sin(), t.cos(), 0.0);
        let v1 = 0.4 * perp(t1) + 1.5 * (0.51 + 3.0 * q[1]) * perp(t2) + 0.1 * perp(t5);
        let v3 = 3.0 * Vector3::new(t2.cos(), t2.sin(), 0.0);
        assert_relative_eq!(jac.fixed_view::<3, 1>(0, 0).into_owned(), v1, epsilon = TOL);
        assert_relative_eq!(
            jac.fixed_view::<3, 1>(3, 0).into_owned(),
            Vector3::z(),
            epsilon = TOL
        );
        assert_relative_eq!(jac.fixed_view::<3, 1>(0, 1).into_owned(), v3, epsilon = TOL);
        assert_relative_eq!(
            jac.fixed_view::<3, 1>(3, 1).into_owned(),
            Vector3::zeros(),
            epsilon = TOL
        );
        // And against central differences of the FK.
        let h = 1e-7;
        for i in 0..2 {
            let (mut qp, mut qm) = (q.clone(), q.clone());
            qp[i] += h;
            qm[i] -= h;
            let (pp, pm) = (model.tcp_pose(&qp), model.tcp_pose(&qm));
            let v = (pp.translation.vector - pm.translation.vector) / (2.0 * h);
            let w = (pp.rotation * pm.rotation.inverse()).scaled_axis() / (2.0 * h);
            assert_relative_eq!(jac.fixed_view::<3, 1>(0, i).into_owned(), v, epsilon = 1e-7);
            assert_relative_eq!(jac.fixed_view::<3, 1>(3, i).into_owned(), w, epsilon = 1e-7);
        }
    }
}

#[test]
fn ik_round_trips_through_mimic_joints() {
    let model = model();
    let opts = IkOptions::default();
    let mut rng = Rng::new(9);
    for _ in 0..100 {
        let q_true = rng.q(&model, 0.02);
        let target = model.tcp_pose(&q_true);
        let seed = [
            q_true[0] + rng.uniform(-0.2, 0.2),
            q_true[1] + rng.uniform(-0.02, 0.02),
        ];
        let sol = model
            .ik(&target, &seed, &opts)
            .expect("IK from a nearby seed");
        let (dt, dr) = pose_distance(&model.tcp_pose(&sol.q), &target);
        assert!(dt <= 1e-9 && dr <= 1e-9, "residual {dt} m, {dr} rad");
        model.check_q(&sol.q, 0.0).unwrap();
    }
}

#[test]
fn invalid_mimics_are_refused() {
    let joints = [("j1", -3.0, 3.0), ("j3", 0.0, 0.2)];
    let err = |text: String| {
        let e = RobotModel::from_urdf_str(&text, &manifest(&joints)).unwrap_err();
        assert!(matches!(e, Error::InvalidModel(_)), "{e}");
        e.to_string()
    };
    let missing = urdf().replace(
        r#"<mimic joint="j1" multiplier="0.5""#,
        r#"<mimic joint="nope" multiplier="0.5""#,
    );
    assert!(err(missing).contains("`nope`, which is not a URDF joint"));
    let fixed = urdf().replace(r#"<mimic joint="j1"/>"#, r#"<mimic joint="tool"/>"#);
    assert!(err(fixed).contains("names the fixed joint `tool`"));
    let cycle = urdf().replace(
        r#"<axis xyz="0 1 0"/><limit lower="0" upper="0.04" effort="1" velocity="1"/></joint>"#,
        r#"<axis xyz="0 1 0"/><limit lower="0" upper="0.04" effort="1" velocity="1"/>
    <mimic joint="finger_b"/></joint>"#,
    );
    assert!(err(cycle).contains("form a cycle"));
    // The manifest may not list a mimic joint.
    let listed = RobotModel::from_urdf_str(
        &urdf(),
        &manifest(&[("j1", -3.0, 3.0), ("j2", -3.0, 3.0), ("j3", 0.0, 0.2)]),
    )
    .unwrap_err()
    .to_string();
    assert!(listed.contains("mimic joints excluded"), "{listed}");
    // Unsupported joint types are still refused, by name.
    let planar = urdf().replace(
        r#"name="finger_a" type="prismatic""#,
        r#"name="finger_a" type="planar""#,
    );
    assert!(err(planar).contains("`planar` is not supported"));
}
