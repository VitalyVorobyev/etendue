//! The twin's laser (P20d2): each calibrated plane as a [`GtLaser`] of its camera, and in each
//! view the stripe where the real extractor found it, on the true stripe.
//!
//! A real stripe pixel is back-projected (calibration-rs's camera model) onto the target, and the
//! point taken to the nearest point of the true stripe: the line where the calibrated plane meets
//! the target's plane. The twin's stripe is those points, in the real pixels' order, so it covers
//! the real stripe's extent, gaps and density. They are the laser-stripe ground truth's
//! [`GtStripe`] points (target frame), projected like every other point, and [`crate::observe`]
//! adds the laser noise to them. Unlike [`crate::laser::stripe`], no fan or printed extent
//! clips them: the real images already did.

use nalgebra::{Isometry3, Point2, Point3, Vector3};
use vision_calibration_core::CameraModel;

use super::TwinCamera;
use crate::dataset::{GtLaser, GtStripe, GtStripeView};
use crate::gt::{BoardPoint, GtPoint};
use crate::laser::GtPlane;
use crate::{Error, Result};

/// The twin's id of camera `camera`'s laser.
#[must_use]
pub fn laser_id(camera: &str) -> String {
    format!("{camera}_laser")
}

/// The lasers of `cameras`, one per camera with a plane: its plane in every camera's frame and
/// in the rig's (the reference camera's, as calibration-rs's).
pub(super) fn lasers(cameras: &[TwinCamera]) -> Vec<GtLaser> {
    cameras
        .iter()
        .filter_map(|c| {
            let plane = c.laser_plane.as_ref()?;
            let rig_se3_cam = c.cam_se3_rig.inverse();
            Some(GtLaser {
                id: laser_id(&c.id),
                camera: Some(c.id.clone()),
                rig_plane: plane.moved("rig", &rig_se3_cam),
                camera_planes: cameras
                    .iter()
                    .map(|o| plane.moved(&o.id, &(o.cam_se3_rig * rig_se3_cam)))
                    .collect(),
                camera_apexes: Vec::new(),
            })
        })
        .collect()
}

/// One camera's stripe in one view: the [`GtStripe`] of its laser and what the camera sees of it.
///
/// # Errors
///
/// A pixel whose ray misses the target's plane, a plane parallel to the target, or a stripe point
/// behind the camera.
pub(super) fn stripe(
    model: &CameraModel,
    camera: &TwinCamera,
    camera_se3_target: &Isometry3<f64>,
    pixels: &[[f64; 2]],
) -> Result<(GtStripe, GtStripeView)> {
    let plane = camera.laser_plane.as_ref().ok_or_else(|| {
        Error::InvalidInput(format!(
            "camera {}: laser pixels, but no laser plane",
            camera.id
        ))
    })?;
    let id = laser_id(&camera.id);
    let mut points = Vec::with_capacity(pixels.len());
    let mut seen = Vec::with_capacity(pixels.len());
    for px in pixels {
        let [x, y] = on_stripe(model, camera_se3_target, plane, *px).ok_or_else(|| {
            Error::InvalidInput(format!(
                "camera {}: a laser pixel {px:?} does not meet the true stripe",
                camera.id
            ))
        })?;
        let p = camera_se3_target * Point3::new(x, y, 0.0);
        let pixel = (p.z > 0.0)
            .then(|| model.project_point_c(&p.coords))
            .flatten()
            .ok_or_else(|| {
                Error::InvalidInput(format!(
                    "camera {}: a stripe point is behind the camera",
                    camera.id
                ))
            })?;
        seen.push(GtPoint {
            point: points.len(),
            pixel: Some([pixel.x, pixel.y]),
            occluded: None,
        });
        points.push(BoardPoint::planar([x, y], None, None));
    }
    Ok((
        GtStripe {
            laser: id.clone(),
            points,
            width_m: Vec::new(),
        },
        GtStripeView {
            laser: id,
            points: seen,
        },
    ))
}

/// The point of the true stripe nearest to where `px`'s ray meets the target (target frame,
/// metres, `z = 0`): the ray met with the target's plane, then projected onto the line `plane`
/// (camera frame) draws on it. `None` when the ray runs parallel to the target or meets it behind
/// the camera, or the plane is parallel to the target.
fn on_stripe(
    model: &CameraModel,
    camera_se3_target: &Isometry3<f64>,
    plane: &GtPlane,
    px: [f64; 2],
) -> Option<[f64; 2]> {
    let target_se3_camera = camera_se3_target.inverse();
    let ray = model.backproject_pixel(&Point2::new(px[0], px[1]));
    let o = target_se3_camera * Point3::from(ray.origin);
    let d: Vector3<f64> = target_se3_camera.rotation * ray.direction;
    if d.z == 0.0 {
        return None;
    }
    let s = -o.z / d.z;
    if s.is_nan() || s <= 0.0 {
        return None;
    }
    let (x, y) = (o.x + s * d.x, o.y + s * d.y);
    // The plane in the target's frame; on `z = 0` it is the line `a x + b y + c = 0`.
    let line = plane.moved("target", &target_se3_camera);
    let [a, b, _] = line.normal;
    let norm2 = a * a + b * b;
    if norm2 < 1e-24 {
        return None;
    }
    let k = (a * x + b * y + line.distance) / norm2;
    Some([x - k * a, y - k * b])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::laser::PlaneConvention;
    use nalgebra::{Translation3, UnitQuaternion};
    use vision_calibration_core::{
        BrownConrady5, CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    fn camera() -> TwinCamera {
        TwinCamera {
            id: "cam".into(),
            params: CameraParams::new(
                ProjectionParams::Pinhole,
                DistortionParams::BrownConrady5 {
                    params: BrownConrady5 {
                        k1: -0.1,
                        k2: 0.02,
                        k3: 0.0,
                        p1: 1e-4,
                        p2: -2e-4,
                        iters: 8,
                    },
                },
                SensorParams::Identity,
                FxFyCxCy {
                    fx: 1000.0,
                    fy: 1001.0,
                    cx: 640.0,
                    cy: 480.0,
                },
            ),
            resolution: [1280, 960],
            cam_se3_rig: Isometry3::translation(0.1, 0.0, 0.0),
            // A plane through the camera's x axis, tilted 20° about it: it meets a target ahead.
            laser_plane: Some(GtPlane {
                frame: "cam".into(),
                convention: PlaneConvention::UnitNormalOffsetM,
                normal: [0.0, 20f64.to_radians().cos(), 20f64.to_radians().sin()],
                distance: -0.02,
            }),
        }
    }

    /// A target 0.5 m ahead, turned a little.
    fn camera_se3_target() -> Isometry3<f64> {
        Isometry3::from_parts(
            Translation3::new(-0.1, -0.08, 0.5),
            UnitQuaternion::from_scaled_axis(Vector3::new(0.1, -0.15, 0.2)),
        )
    }

    #[test]
    fn stripe_points_are_on_the_plane_and_the_target_near_the_pixels() {
        let cam = camera();
        let model = cam.params.build().unwrap();
        let pose = camera_se3_target();
        let plane = cam.laser_plane.clone().unwrap();
        // Pixels a little off the true stripe: walk the stripe, project, displace.
        let (n, d) = (Vector3::from(plane.normal), plane.distance);
        let pixels: Vec<[f64; 2]> = (0..20)
            .map(|i| {
                let x = 0.01 * f64::from(i);
                // The target point (x, y, 0) on the plane: n·(R p + t) + d = 0.
                let r = pose.rotation * Vector3::new(x, 0.0, 0.0);
                let ry = pose.rotation * Vector3::y();
                let y = -(n.dot(&(r + pose.translation.vector)) + d) / n.dot(&ry);
                let p = pose * Point3::new(x, y, 0.0);
                let px = model.project_point_c(&p.coords).unwrap();
                [px.x + 0.3, px.y - 0.2]
            })
            .collect();
        let (gt, seen) = stripe(&model, &cam, &pose, &pixels).unwrap();
        assert_eq!(gt.points.len(), pixels.len());
        assert_eq!(seen.laser, "cam_laser");
        for ((b, s), px) in gt.points.iter().zip(&seen.points).zip(&pixels) {
            let p = pose * b.xyz();
            assert!((n.dot(&p.coords) + d).abs() < 1e-12, "on the plane");
            let at = s.pixel.unwrap();
            let off = (at[0] - px[0]).hypot(at[1] - px[1]);
            assert!(off < 0.5, "{off} px from its pixel");
        }
        // A pixel on the stripe is its own nearest point.
        let (_, exact) = stripe(&model, &cam, &pose, &[pixels[3]]).unwrap();
        let back = exact.points[0].pixel.unwrap();
        let (_, again) = stripe(&model, &cam, &pose, &[back]).unwrap();
        let p = again.points[0].pixel.unwrap();
        assert!((p[0] - back[0]).hypot(p[1] - back[1]) < 1e-9);
    }

    #[test]
    fn lasers_name_their_camera_and_carry_the_plane_into_every_frame() {
        let mut other = camera();
        other.id = "other".into();
        other.laser_plane = None;
        other.cam_se3_rig = Isometry3::translation(-0.1, 0.0, 0.0);
        let cams = [camera(), other];
        let lasers = lasers(&cams);
        assert_eq!(lasers.len(), 1);
        let l = &lasers[0];
        assert_eq!(
            (l.id.as_str(), l.camera.as_deref()),
            ("cam_laser", Some("cam"))
        );
        assert_eq!(l.camera_planes[0], cams[0].laser_plane.clone().unwrap());
        // A point of the plane in the camera's frame is on the plane in the other camera's.
        let plane = cams[0].laser_plane.as_ref().unwrap();
        let p = Point3::new(0.3, 0.0, -plane.distance / plane.normal[2]);
        let q = cams[1].cam_se3_rig * cams[0].cam_se3_rig.inverse() * p;
        let o = &l.camera_planes[1];
        assert_eq!(o.frame, "other");
        assert!((Vector3::from(o.normal).dot(&q.coords) + o.distance).abs() < 1e-12);
        let no_plane = stripe(
            &cams[0].params.build().unwrap(),
            &cams[1],
            &camera_se3_target(),
            &[[1.0, 2.0]],
        );
        assert!(no_plane.is_err());
    }
}
