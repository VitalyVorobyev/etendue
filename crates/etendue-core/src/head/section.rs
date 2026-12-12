//! The Scheimpflug drawing: a head in its section, the plane through the camera's axis
//! perpendicular to the laser plane.

use nalgebra::{Point2, Point3, Vector2, Vector3};
use serde::Serialize;

use super::{Head, Window};
use crate::Result;
use crate::optics::camera::CardinalPoints;
use crate::optics::paraxial::{ray_through, sensor_pixel};

/// A 2-D point or direction in the section, `(s, z)`.
pub type P2 = [f64; 2];

/// One traced ray, in the section: object → entrance pupil → exit pupil → sensor (and the image
/// point every ray from the object passes through).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SectionRay {
    /// `chief` or `marginal`.
    pub kind: &'static str,
    pub object: P2,
    pub entrance: P2,
    pub exit: P2,
    pub image: P2,
    pub on_sensor: P2,
}

/// A line in the section: a point on it and a unit direction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Line2 {
    pub point: P2,
    pub direction: P2,
}

/// A ray in 3-D: a point on it and a unit direction.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Ray3 {
    pub point: [f64; 3],
    pub direction: [f64; 3],
}

/// A plane in 3-D: a point on it and its unit normal.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Plane3 {
    pub point: [f64; 3],
    pub normal: [f64; 3],
}

/// The camera in 3-D, in its body frame (m), for an anatomy view.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Solid {
    /// The sensor's corners, at pixels `(0, 0)`, `(w, 0)`, `(w, h)` and `(0, h)`.
    pub sensor: [[f64; 3]; 4],
    /// The field's edge rays from the entrance pupil, through those corners.
    pub field: [Ray3; 4],
    /// The plane of best focus.
    pub focus: Plane3,
}

/// Everything the Scheimpflug drawing needs, in the section's `(s, z)` (m).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section {
    /// The section's `s` axis in the camera's body frame (`z` is the camera axis).
    pub s_axis: [f64; 3],
    /// The lens's points on the axis (`z`).
    pub cardinal_points: CardinalPoints,
    /// Entrance and exit pupil radii.
    pub entrance_radius: f64,
    pub exit_radius: f64,
    /// The sensor where the section cuts it.
    pub sensor: [P2; 2],
    /// The plane of best focus's trace.
    pub focus: Line2,
    /// The laser: its origin, its central ray, and its plane's trace.
    pub laser_origin: P2,
    pub laser_central: P2,
    pub laser_trace: Line2,
    /// The window's range on the laser trace, if a window was given.
    pub window: Option<[P2; 2]>,
    /// Where the sensor's trace crosses the rear principal plane, and the plane of best focus's
    /// the front one: at one height when the Scheimpflug condition holds (the hinge rule).
    pub sensor_at_rear_principal: Option<P2>,
    pub focus_at_front_principal: Option<P2>,
    /// The field: rays from the entrance pupil through the sensor's ends.
    pub field: [Line2; 2],
    /// Chief and marginal rays from each probe point.
    pub rays: Vec<SectionRay>,
    /// Where the blur reaches the limit, near and far of the plane of best focus, along the
    /// section's field (polylines; a far side that never reaches it is left out).
    pub depth_of_field: Option<[Vec<P2>; 2]>,
    /// The same camera in 3-D.
    pub solid: Solid,
}

fn p2(v: Vector2<f64>) -> P2 {
    [v.x, v.y]
}

impl Head {
    /// The section's `s` axis: across the camera axis, in the plane perpendicular to the laser
    /// plane (camera `+y` when the laser plane is perpendicular to the camera's `y–z` plane).
    fn s_axis(&self) -> Vector3<f64> {
        let normal_of_section = Vector3::z().cross(&self.normal);
        let t = if normal_of_section.norm() < 1e-9 {
            Vector3::x()
        } else {
            normal_of_section.normalize()
        };
        Vector3::z().cross(&t)
    }

    /// The Scheimpflug drawing: see [`Section`]. Rays are traced from the laser's central ray at
    /// ranges `probes` (m). With `blur_limit_px`, the depth of field for that blur is drawn.
    ///
    /// # Errors
    ///
    /// Propagates the camera model's errors (a probe inside the front focal plane, say).
    pub fn section(
        &self,
        window: Option<&Window>,
        probes: &[f64],
        blur_limit_px: Option<f64>,
    ) -> Result<Section> {
        let cam = &self.camera;
        let s = self.s_axis();
        let t = s.cross(&Vector3::z()); // the section's normal
        let to2 = |p: &Point3<f64>| -> P2 { [p.coords.dot(&s), p.z] };
        let dir2 = |v: &Vector3<f64>| -> P2 { p2(Vector2::new(v.dot(&s), v.z).normalize()) };
        // A plane (point, normal) where the section cuts it.
        let trace = |point: &Point3<f64>, normal: &Vector3<f64>| -> Line2 {
            let n2 = Vector2::new(normal.dot(&s), normal.z);
            let c = normal.dot(&point.coords);
            let on = n2 * (c / n2.norm_squared());
            Line2 {
                point: p2(on),
                direction: p2(Vector2::new(-n2.y, n2.x).normalize()),
            }
        };
        let cp = *cam.optics().cardinal_points();
        let plane = cam.optics().sensor_plane();
        // The sensor segment: where the section's line on the sensor stays within the image.
        let along = plane.normal.cross(&t).normalize();
        let pitch = cam.optics().pixel_pitch_m();
        let [cx, cy] = cam.optics().principal_point();
        let [w, h] = self.resolution.map(f64::from);
        let mut range = (f64::NEG_INFINITY, f64::INFINITY);
        for (axis, c, extent) in [(plane.x_axis, cx, w), (plane.y_axis, cy, h)] {
            // pixel = c − (t·along·axis)/pitch ∈ [0, extent]
            let k = along.dot(&axis) / pitch;
            if k.abs() > 1e-15 {
                let (t0, t1) = ((c - extent) / k, c / k);
                range = (range.0.max(t0.min(t1)), range.1.min(t0.max(t1)));
            }
        }
        let sensor = [
            to2(&Point3::from(range.0 * along)),
            to2(&Point3::from(range.1 * along)),
        ];
        let focus_plane = cam.optics().plane_of_best_focus();
        let (focus_point, focus_normal) = (focus_plane.point, focus_plane.normal);
        let focus = trace(&focus_point, &focus_normal);
        let laser_trace = trace(&self.origin, &self.normal);
        let line_at = |line: &Line2, z: f64| -> Option<P2> {
            (line.direction[1].abs() > 1e-12).then(|| {
                let k = (z - line.point[1]) / line.direction[1];
                [line.point[0] + k * line.direction[0], z]
            })
        };
        let sensor_line = Line2 {
            point: sensor[0],
            direction: p2((Vector2::from(sensor[1]) - Vector2::from(sensor[0])).normalize()),
        };
        let field_ray = |end: &P2| -> Line2 {
            let [u, v] = [end[0], end[1]];
            let ends = Point3::from(u * s + v * Vector3::z());
            let pixel = sensor_pixel(cam, &ends);
            let (origin, d) = cam.backproject(&pixel);
            Line2 {
                point: to2(&origin),
                direction: dir2(&d),
            }
        };
        let field = [field_ray(&sensor[0]), field_ray(&sensor[1])];
        let r = cam.optics().entrance_pupil_diameter_m() / 2.0;
        let mut rays = Vec::new();
        for &b in probes {
            let object = self.point(0.0, b);
            for (kind, k) in [("chief", 0.0), ("marginal", 1.0), ("marginal", -1.0)] {
                let offset = k * r * s;
                let ray = ray_through(cam, &object, [offset.x, offset.y])?;
                rays.push(SectionRay {
                    kind,
                    object: to2(&ray.object),
                    entrance: to2(&ray.entrance),
                    exit: to2(&ray.exit),
                    image: to2(&ray.image),
                    on_sensor: to2(&ray.on_sensor),
                });
            }
        }
        let depth_of_field =
            blur_limit_px.map(|limit| self.depth_of_field(&field, limit, &to2, &s));
        // The sensor's corners: a pixel is `c − (P·axis)/pitch` along each of its axes.
        let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]];
        let at =
            |[u, v]: [f64; 2]| (cx - u) * pitch * plane.x_axis + (cy - v) * pitch * plane.y_axis;
        let ray3 = |[u, v]: [f64; 2]| {
            let (point, direction) = cam.backproject(&Point2::new(u, v));
            Ray3 {
                point: point.coords.into(),
                direction: direction.into(),
            }
        };
        let solid = Solid {
            sensor: corners.map(|c| at(c).into()),
            field: corners.map(ray3),
            focus: Plane3 {
                point: focus_point.coords.into(),
                normal: focus_normal.into(),
            },
        };
        Ok(Section {
            s_axis: [s.x, s.y, s.z],
            cardinal_points: cp,
            entrance_radius: r,
            exit_radius: cam.optics().exit_pupil_diameter_m() / 2.0,
            sensor,
            focus,
            laser_origin: to2(&self.origin),
            laser_central: dir2(&self.central),
            laser_trace,
            window: window.map(|w| [to2(&self.point(0.0, w.near)), to2(&self.point(0.0, w.far))]),
            sensor_at_rear_principal: line_at(&sensor_line, cp.rear_principal),
            focus_at_front_principal: line_at(&focus, cp.front_principal),
            field,
            rays,
            depth_of_field,
            solid,
        })
    }

    /// Near and far polylines where the blur reaches `limit_px`, along chief rays spread over the
    /// section's field.
    fn depth_of_field(
        &self,
        field: &[Line2; 2],
        limit_px: f64,
        to2: &dyn Fn(&Point3<f64>) -> P2,
        s: &Vector3<f64>,
    ) -> [Vec<P2>; 2] {
        let cam = self.camera.optics();
        let pupil = Point3::new(0.0, 0.0, cam.cardinal_points().entrance_pupil);
        let focus_plane = cam.plane_of_best_focus();
        let (focus_point, focus_normal) = (focus_plane.point, focus_plane.normal);
        let airy_px = cam.airy_diameter_m(self.beam.wavelength) / cam.pixel_pitch_m();
        let blur = |p: &Point3<f64>| {
            cam.coc_px(p)
                .map(|c| libm::hypot(c, airy_px))
                .unwrap_or(f64::INFINITY)
        };
        let (mut near, mut far) = (Vec::new(), Vec::new());
        let dirs = field.map(|l| Vector2::from(l.direction));
        for i in 0..=40 {
            let d2 = dirs[0] + (dirs[1] - dirs[0]) * (f64::from(i) / 40.0);
            let d = (d2.x * s + d2.y * Vector3::z()).normalize();
            // Where this chief ray meets the plane of best focus.
            let denom = focus_normal.dot(&d);
            if denom.abs() < 1e-12 {
                continue;
            }
            let t_focus = focus_normal.dot(&(focus_point - pupil)) / denom;
            if t_focus <= 0.0 {
                continue;
            }
            let at = |t: f64| pupil + t * d;
            let bisect = |mut lo: f64, mut hi: f64| -> f64 {
                // blur(lo) and blur(hi) straddle the limit.
                for _ in 0..80 {
                    let mid = 0.5 * (lo + hi);
                    if (blur(&at(mid)) > limit_px) == (blur(&at(lo)) > limit_px) {
                        lo = mid
                    } else {
                        hi = mid
                    }
                }
                0.5 * (lo + hi)
            };
            if blur(&at(t_focus)) >= limit_px {
                continue;
            }
            // Near: between the front focal plane and the focus.
            let front = cam.cardinal_points().front_focal;
            let t_front = ((front - pupil.z) / d.z).max(0.0) * (1.0 + 1e-9) + 1e-9;
            if t_front < t_focus && blur(&at(t_front)) > limit_px {
                near.push(to2(&at(bisect(t_front, t_focus))));
            }
            // Far: beyond the focus, out to 100 times its distance.
            let t_far = 100.0 * t_focus;
            if blur(&at(t_far)) > limit_px {
                far.push(to2(&at(bisect(t_focus, t_far))));
            }
        }
        [near, far]
    }
}
