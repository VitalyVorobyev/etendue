//! Analytic ground truth ([ADR 0006](https://github.com/VitalyVorobyev/etendue/blob/main/docs/adrs/0006-ground-truth.md)):
//! target feature points projected through the calibration-rs camera model,
//! with per-point visibility.
//!
//! Ground truth is never read back from rendered images: points come from the
//! target's layout, poses from the baked scenario, and pixels from
//! `CameraModel::project_point_c` — the same model the remap LUT inverts.

use nalgebra::{Isometry3, Point3, Vector3};
use serde::{Deserialize, Serialize};
use vision_calibration_core::{CameraModel, TargetCover};

use crate::{Error, Result};

/// A target feature point, in the target frame, metres.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoardPoint {
    /// Position on the target surface, metres: `[x, y]` in the target
    /// frame's `z = 0` plane for a planar target; for a PuzzlePole the
    /// unrolled `[z, arc]` (calib-targets' surface position).
    pub position_m: [f64; 2],
    /// Position in the target frame, when the point is not in its `z = 0` plane: a point of a
    /// target that is not planar (a PuzzlePole), or a laser stripe's point on a cover's top
    /// face (`z` the cover's thickness). A planar point is `[x, y, 0]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xyz_m: Option<[f64; 3]>,
    /// Outward surface normal there, when the target is not planar; a planar
    /// target faces +Z.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal: Option<[f64; 3]>,
    /// Grid coordinate on the board (column, row), if the layout has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<[i32; 2]>,
    /// Point id within the board, if the layout numbers its points.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
}

impl BoardPoint {
    /// A point of a planar target.
    #[must_use]
    pub fn planar(position_m: [f64; 2], grid: Option<[i32; 2]>, id: Option<u32>) -> Self {
        Self {
            position_m,
            xyz_m: None,
            normal: None,
            grid,
            id,
        }
    }

    /// Position in the target frame.
    #[must_use]
    pub fn xyz(&self) -> Point3<f64> {
        let [x, y, z] = self
            .xyz_m
            .unwrap_or([self.position_m[0], self.position_m[1], 0.0]);
        Point3::new(x, y, z)
    }

    /// Outward surface normal in the target frame.
    #[must_use]
    pub fn surface_normal(&self) -> Vector3<f64> {
        let [x, y, z] = self.normal.unwrap_or([0.0, 0.0, 1.0]);
        Vector3::new(x, y, z)
    }
}

/// Why a point is not visible, if it is not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Occlusion {
    /// On or behind the camera plane, or rejected by the projection chain.
    BehindCamera,
    /// Projected outside the image, or within the border margin of its edge.
    OutsideImage,
    /// The target faces away from the camera at this point.
    BackFacing,
    /// A mesh of the scene (a robot link, a part) is in the line of sight; for a laser-stripe
    /// point, or in the laser's path to it ([`crate::occlusion`], P22a).
    Blocked,
}

/// One target point in one view.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GtPoint {
    /// Index into the target's [`BoardPoint`] list.
    pub point: usize,
    /// Projected pixel `[u, v]`; absent when the point is behind the camera.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pixel: Option<[f64; 2]>,
    /// `None` when visible; otherwise the first test the point failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub occluded: Option<Occlusion>,
}

impl GtPoint {
    /// Whether the point passed every visibility test.
    #[must_use]
    pub fn visible(&self) -> bool {
        self.occluded.is_none()
    }
}

/// The geometric-tier visibility tests of ADR 0006 (the photometric tier adds
/// render occlusion).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisibilitySpec {
    /// Border margin in pixels: a point closer than this to an image edge is
    /// not visible.
    pub margin_px: f64,
}

impl Default for VisibilitySpec {
    fn default() -> Self {
        Self { margin_px: 2.0 }
    }
}

/// The points a camera centred at `eye` (target frame) images for the pattern points `points`
/// under `cover`: where each one's refracted ray leaves the cover's top surface
/// (calibration-rs's [`TargetCover::exit_point`]; the pattern on `z = 0`, the cover on the
/// camera's side). Labels and normals are kept, so [`project_points`] of the result gives the
/// pixels the camera sees, with the visibility tests of the pattern's facing.
///
/// For a planar target: a point's own `z` is honoured, but a cover is only defined over a plane.
///
/// # Errors
///
/// [`Error::InvalidInput`] for an eye inside the cover's thickness (`0 < z < t`), where no ray
/// leaves the top surface towards it.
pub fn seen_through(
    cover: &TargetCover,
    eye: &Point3<f64>,
    points: &[BoardPoint],
) -> Result<Vec<BoardPoint>> {
    if eye.z > 0.0 && eye.z < cover.thickness_m() {
        return Err(Error::InvalidInput(format!(
            "a camera {} m above the pattern is inside its {} m cover",
            eye.z,
            cover.thickness_m()
        )));
    }
    Ok(points
        .iter()
        .map(|bp| {
            let q = cover.exit_point(eye, &bp.xyz());
            BoardPoint {
                xyz_m: Some([q.x, q.y, q.z]),
                ..bp.clone()
            }
        })
        .collect())
}

/// Project `points` (target frame) into a camera.
///
/// `camera` is the calibration-rs model, `resolution` its image size, and the
/// poses are world poses of the camera (CV axes) and the target. The image
/// spans `[edge, edge + W] × [edge, edge + H]` with `edge` the
/// pixel-centre convention's edge (see [`crate::PixelCentre::edge`]); the
/// margin is measured from those edges.
#[must_use]
pub fn project_points(
    camera: &CameraModel,
    resolution: [u32; 2],
    world_se3_camera: &Isometry3<f64>,
    world_se3_target: &Isometry3<f64>,
    points: &[BoardPoint],
    visibility: &VisibilitySpec,
    edge: f64,
) -> Vec<GtPoint> {
    let camera_se3_target = world_se3_camera.inverse() * world_se3_target;
    let (w, h) = (f64::from(resolution[0]), f64::from(resolution[1]));
    let m = visibility.margin_px;
    points
        .iter()
        .enumerate()
        .map(|(i, bp)| {
            let p = camera_se3_target * bp.xyz();
            // The surface's outward normal there, in the camera frame.
            let normal = camera_se3_target * bp.surface_normal();
            let pixel = if p.z > 0.0 {
                camera.project_point_c(&p.coords)
            } else {
                None
            };
            let occluded = match pixel {
                None => Some(Occlusion::BehindCamera),
                Some(px)
                    if !(px.x >= edge + m
                        && px.x <= edge + w - m
                        && px.y >= edge + m
                        && px.y <= edge + h - m) =>
                {
                    Some(Occlusion::OutsideImage)
                }
                // Facing: the ray from the point to the camera centre is on
                // the normal's side of the target plane.
                Some(_) if normal.dot(&(-p.coords)) <= 0.0 => Some(Occlusion::BackFacing),
                Some(_) => None,
            };
            GtPoint {
                point: i,
                pixel: pixel.map(|px| [px.x, px.y]),
                occluded,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{Translation3, UnitQuaternion};
    use vision_calibration_core::{
        CameraParams, DistortionParams, FxFyCxCy, ProjectionParams, SensorParams,
    };

    fn camera() -> CameraModel {
        CameraParams::new(
            ProjectionParams::Pinhole,
            DistortionParams::None,
            SensorParams::Identity,
            FxFyCxCy {
                fx: 100.0,
                fy: 100.0,
                cx: 49.5,
                cy: 39.5,
            },
        )
        .build()
        .unwrap()
    }

    fn pt(x: f64, y: f64) -> BoardPoint {
        BoardPoint::planar([x, y], None, None)
    }

    #[test]
    fn classifies_each_visibility_case() {
        // Camera at the origin looking down +Z; the target 1 m ahead, facing
        // the camera (its +Z points back at it: rotated π about X).
        let target = Isometry3::from_parts(
            Translation3::new(0.0, 0.0, 1.0),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), std::f64::consts::PI),
        );
        let points = [pt(0.0, 0.0), pt(0.495, 0.0), pt(0.1, 0.0)];
        let gt = project_points(
            &camera(),
            [100, 80],
            &Isometry3::identity(),
            &target,
            &points,
            &VisibilitySpec::default(),
            -0.5,
        );
        assert!(gt[0].visible());
        let [u, v] = gt[0].pixel.unwrap();
        assert!((u - 49.5).abs() < 1e-12 && (v - 39.5).abs() < 1e-12);
        // 0.495 m to the side at 1 m: u = 99 — within 2 px of the right edge (99.5).
        assert_eq!(gt[1].occluded, Some(Occlusion::OutsideImage));
        assert!(gt[2].visible());

        // The same target turned around faces away.
        let away = Isometry3::translation(0.0, 0.0, 1.0);
        let gt = project_points(
            &camera(),
            [100, 80],
            &Isometry3::identity(),
            &away,
            &points,
            &VisibilitySpec::default(),
            -0.5,
        );
        assert_eq!(gt[0].occluded, Some(Occlusion::BackFacing));

        // Behind the camera.
        let behind = Isometry3::translation(0.0, 0.0, -1.0);
        let gt = project_points(
            &camera(),
            [100, 80],
            &Isometry3::identity(),
            &behind,
            &points,
            &VisibilitySpec::default(),
            -0.5,
        );
        assert_eq!(gt[0].occluded, Some(Occlusion::BehindCamera));
        assert_eq!(gt[0].pixel, None);
        let json = serde_json::to_string(&gt[0]).unwrap();
        assert_eq!(json, r#"{"point":0,"occluded":"behind_camera"}"#);
    }

    #[test]
    fn a_cover_shows_each_point_where_its_ray_leaves_the_glass() {
        let cover = TargetCover::new(0.0016, 1.5).unwrap();
        let points = [pt(0.0, 0.0), pt(0.05, -0.02)];
        // Straight above the first point, 0.3 m up: it is seen on its normal, raised by t.
        let eye = Point3::new(0.0, 0.0, 0.3);
        let seen = seen_through(&cover, &eye, &points).unwrap();
        assert_eq!(seen[0].xyz(), Point3::new(0.0, 0.0, 0.0016));
        assert_eq!(seen[1].position_m, points[1].position_m);
        // The second is seen off its normal: displaced toward the camera's foot point, less
        // than the straight line through the cover would put it.
        let q = seen[1].xyz();
        assert_eq!(q.z, 0.0016);
        let straight = 0.05 * (1.0 - 0.0016 / 0.3);
        assert!(q.x < 0.05 && q.x > straight, "{}", q.x);
        // Snell at the top face: n · sin(θ_glass) = sin(θ_air).
        let (inside, outside) = (q - points[1].xyz(), eye - q);
        let sin = |v: Vector3<f64>| v.xy().norm() / v.norm();
        assert!((1.5 * sin(inside) - sin(outside)).abs() < 1e-12);
        // And far off the normal (60°).
        let eye = Point3::new(0.3 * 3f64.sqrt(), 0.0, 0.3);
        let q = seen_through(&cover, &eye, &points).unwrap()[0].xyz();
        let (inside, outside) = (q - points[0].xyz(), eye - q);
        assert!((1.5 * sin(inside) - sin(outside)).abs() < 1e-12);
        // A camera inside the glass sees nothing through it.
        assert!(seen_through(&cover, &Point3::new(0.0, 0.0, 0.001), &points).is_err());
    }
}
