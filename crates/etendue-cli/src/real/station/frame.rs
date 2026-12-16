//! The symmetric frame of a calibrated rig.
//!
//! calibration-rs's rig frame is its reference camera's. A rig is designed about its axis, so
//! its component is expressed in the frame the design uses ([`etendue_scene::RigLayout`]):
//! - the origin at the centroid of the cameras' centres of projection (their entrance pupils);
//! - +Z along the mean viewing direction (the sum of the cameras' +Z);
//! - +X towards camera 0, made perpendicular to +Z.
//!
//! A single camera, or cameras whose first sits on the axis, keep the reference camera's +X
//! (made perpendicular to +Z).

use anyhow::{Result, ensure};
use nalgebra::{Isometry3, Matrix3, Rotation3, Translation3, UnitQuaternion, Vector3};

/// `symmetric_se3_rig` for cameras at `rig_se3_camera` (their projection frames; module docs).
///
/// # Errors
///
/// No camera, or cameras whose viewing directions cancel.
pub fn symmetric_se3_rig(rig_se3_camera: &[Isometry3<f64>]) -> Result<Isometry3<f64>> {
    ensure!(!rig_se3_camera.is_empty(), "the rig has no camera");
    let n = rig_se3_camera.len() as f64;
    let centroid = rig_se3_camera
        .iter()
        .map(|p| p.translation.vector)
        .sum::<Vector3<f64>>()
        / n;
    let axis: Vector3<f64> = rig_se3_camera
        .iter()
        .map(|p| p.rotation * Vector3::z())
        .sum();
    ensure!(
        axis.norm() > 1e-6 * n,
        "the cameras' viewing directions cancel: the rig has no axis"
    );
    let z = axis.normalize();
    let across = |v: Vector3<f64>| v - z * z.dot(&v);
    let towards_first = across(rig_se3_camera[0].translation.vector - centroid);
    let x = if towards_first.norm() > 1e-6 {
        towards_first.normalize()
    } else {
        let reference = across(rig_se3_camera[0].rotation * Vector3::x());
        ensure!(
            reference.norm() > 1e-6,
            "the first camera looks along its own +X"
        );
        reference.normalize()
    };
    let y = z.cross(&x);
    // The rig's axes in the symmetric frame are the rows.
    let rotation = Rotation3::from_matrix_unchecked(Matrix3::from_rows(&[
        x.transpose(),
        y.transpose(),
        z.transpose(),
    ]));
    let rotation = UnitQuaternion::from_rotation_matrix(&rotation);
    Ok(Isometry3::from_parts(
        Translation3::from(-(rotation * centroid)),
        rotation,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_frame_centres_the_pupils_with_camera_0_on_x() {
        // Three cameras on a ring about an arbitrary axis, in an arbitrary frame.
        let any = Isometry3::new(Vector3::new(0.3, -0.2, 0.1), Vector3::new(0.4, 1.1, -0.7));
        let cameras: Vec<Isometry3<f64>> = (0..3)
            .map(|i| {
                let phi = 0.5 + std::f64::consts::TAU * f64::from(i) / 3.0;
                let at = Vector3::new(0.05 * phi.cos(), 0.05 * phi.sin(), 0.0);
                // Tilted towards the axis by 0.2 rad.
                let tilt = UnitQuaternion::from_axis_angle(
                    &nalgebra::Unit::new_normalize(Vector3::new(-phi.sin(), phi.cos(), 0.0)),
                    -0.2,
                );
                any * Isometry3::from_parts(Translation3::from(at), tilt)
            })
            .collect();
        let s = symmetric_se3_rig(&cameras).unwrap();
        let placed: Vec<Isometry3<f64>> = cameras.iter().map(|c| s * c).collect();
        let centre: Vector3<f64> = placed.iter().map(|p| p.translation.vector).sum();
        assert!(centre.norm() < 1e-14);
        let axis: Vector3<f64> = placed.iter().map(|p| p.rotation * Vector3::z()).sum();
        assert!((axis.normalize() - Vector3::z()).norm() < 1e-14);
        let first = placed[0].translation.vector;
        assert!(
            (first - Vector3::new(0.05, 0.0, 0.0)).norm() < 1e-14,
            "{first}"
        );
        // Counter-clockwise order is kept.
        assert!(placed[1].translation.vector.y > 0.0);
    }

    #[test]
    fn one_camera_keeps_its_own_axes() {
        let camera = Isometry3::new(Vector3::new(0.1, 0.2, 0.3), Vector3::new(0.0, 0.0, 0.4));
        let s = symmetric_se3_rig(&[camera]).unwrap();
        let placed = s * camera;
        assert!(placed.translation.vector.norm() < 1e-15);
        assert!(placed.rotation.angle() < 1e-14);
        assert!(symmetric_se3_rig(&[]).is_err());
    }
}
