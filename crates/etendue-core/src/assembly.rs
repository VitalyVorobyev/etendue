//! How a rig's line lasers are assembled with its cameras: what each camera sees of its own
//! laser on a plane across the rig's axis, and the polygon the laser planes draw there.
//!
//! An inspection ring is built so that, on a surface normal to the rig's axis (its +Z):
//! - each laser's line lies along its camera's image rows, so depth moves the line straight up or
//!   down the image and the stripe detector scans columns;
//! - the lines of all the lasers close a regular polygon around the axis.
//!
//! [`check`] measures both on the planes `z = h` of a range of heights `h`, for the rig a
//! [`RigDesign`] expands to (its units as built, when it has them):
//! - the stripe of laser `i` in camera `i` at its point nearest the principal point: where it is,
//!   the angle of its tangent from the image +X (there a radial distortion leaves the direction
//!   of the line as it is), the triangulation angle (between the camera's ray and the laser's
//!   plane), and how much of the image's width the lit part of the line crosses;
//! - the polygon: its vertices are where the lines of neighbouring lasers (in azimuth) meet; its
//!   sides' relative spread, its centre's distance from the axis and its inradius.
//!
//! A camera with optics projects from its entrance pupil with its derived pinhole
//! ([`crate::from_scene::derive`]). Transcendentals go through `libm` (wasm parity).

use nalgebra::{Isometry3, Point2, Point3, Vector2, Vector3};
use serde::{Deserialize, Serialize};
use vision_calibration_core::CameraModel;

use etendue_scene::{CameraSpec, FrameRef, LaserSpec, RigDesign};

use crate::from_scene::derive;
use crate::{Error, Result};

/// The frame a rig is expanded in.
const RIG: &str = "rig";
/// Half the length of a laser's line that is searched, metres, and its sampling step.
const HALF_LINE_M: f64 = 0.4;
const LINE_STEP_M: f64 = 2.5e-4;
/// The step of a scan that only looks for the point nearest the principal point.
const COARSE_STEP_M: f64 = 2e-3;

/// One camera's view of its laser's line on the plane `z = height_m`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct StripeAt {
    /// The plane's height along the rig's axis, metres.
    pub height_m: f64,
    /// The pixel of the line's point nearest the principal point.
    pub pixel: [f64; 2],
    /// The angle of the line's tangent there from the image +X, radians, in `(−π/2, π/2]`.
    pub angle_rad: f64,
    /// Whether that pixel is in the image and that point is lit (within the fan's angle and
    /// reach).
    pub visible: bool,
    /// The angle between the camera's ray to that point and the laser's plane, radians.
    pub triangulation_rad: f64,
    /// The image columns the lit line crosses, `[first, last]` (to the scan's step along the
    /// line, a quarter of a millimetre); `None` when none of it is in the image.
    pub lit_columns: Option<[f64; 2]>,
}

/// A laser and the camera that images it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PairCheck {
    /// The camera's id.
    pub camera: String,
    /// The laser's id.
    pub laser: String,
    /// The stripe at every height asked for; a height whose line the camera does not project
    /// at all is left out.
    pub stripes: Vec<StripeAt>,
}

/// The polygon the laser lines draw on the plane `z = height_m`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PolygonAt {
    /// The plane's height along the rig's axis, metres.
    pub height_m: f64,
    /// Mean distance of the lines from the axis, metres, negative once the planes have crossed
    /// it (each line counted on its own laser's side).
    pub inradius_m: f64,
    /// The sides' spread, `(longest − shortest) / mean`.
    pub side_spread: f64,
    /// Distance of the vertices' centroid from the axis, metres.
    pub centre_offset_m: f64,
}

/// What [`check`] measures.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Assembly {
    /// Every laser with a camera, in the lasers' order.
    pub pairs: Vec<PairCheck>,
    /// The polygon at every height (three lasers or more).
    pub polygons: Vec<PolygonAt>,
}

impl Assembly {
    /// The largest `|angle|` of a visible stripe, radians (`None`: no stripe is visible).
    #[must_use]
    pub fn max_stripe_angle_rad(&self) -> Option<f64> {
        self.visible().map(|s| s.angle_rad.abs()).reduce(f64::max)
    }

    /// The range of the visible stripes' triangulation angles, radians.
    #[must_use]
    pub fn triangulation_range_rad(&self) -> Option<[f64; 2]> {
        self.visible()
            .map(|s| s.triangulation_rad)
            .fold(None, |acc, t| {
                Some(acc.map_or([t, t], |[lo, hi]: [f64; 2]| [lo.min(t), hi.max(t)]))
            })
    }

    /// The largest side spread of a polygon.
    #[must_use]
    pub fn max_side_spread(&self) -> Option<f64> {
        self.polygons.iter().map(|p| p.side_spread).reduce(f64::max)
    }

    /// The largest distance of a polygon's centre from the axis, metres.
    #[must_use]
    pub fn max_centre_offset_m(&self) -> Option<f64> {
        self.polygons
            .iter()
            .map(|p| p.centre_offset_m)
            .reduce(f64::max)
    }

    fn visible(&self) -> impl Iterator<Item = &StripeAt> {
        self.pairs
            .iter()
            .flat_map(|p| &p.stripes)
            .filter(|s| s.visible)
    }
}

/// A camera at its projection frame and its laser, in the rig's frame.
struct Pair {
    camera: String,
    laser: String,
    camera_se3_rig: Isometry3<f64>,
    model: CameraModel,
    principal: Point2<f64>,
    size: [f64; 2],
    laser_se3_rig: Isometry3<f64>,
    /// The plane `normal · p = offset`, the normal on the emitter's side of the axis.
    normal: Vector3<f64>,
    offset: f64,
    half_angle: f64,
    length: f64,
}

fn invalid(reason: String) -> Error {
    Error::InvalidInput { reason }
}

/// The pairs of `cameras` and `lasers` (as a rig expands, in [`RIG`]).
fn pairs(cameras: &[CameraSpec], lasers: &[LaserSpec]) -> Result<Vec<Pair>> {
    let find = |id: &str| cameras.iter().find(|c| c.id == id);
    let mut out = Vec::new();
    for l in lasers {
        let Some(c) = l.camera.as_deref().and_then(find) else {
            continue;
        };
        let (params, rig_se3_projection) = match &c.optics {
            Some(optics) => {
                let (pinhole, mech_se3_projection) = derive(optics, &c.params)?;
                (pinhole, c.parent_se3_self * mech_se3_projection)
            }
            None => (c.params.clone(), c.parent_se3_self),
        };
        let rig_se3_laser = if l.parent == FrameRef::from(RIG) {
            l.parent_se3_self
        } else {
            let parent = find(l.parent.as_str()).ok_or_else(|| {
                invalid(format!(
                    "laser `{}` hangs on `{}`, which is not the rig or one of its cameras",
                    l.id,
                    l.parent.as_str()
                ))
            })?;
            parent.parent_se3_self * l.parent_se3_self
        };
        let model = params
            .build()
            .map_err(|e| invalid(format!("camera `{}` does not build: {e}", c.id)))?;
        let mut normal = rig_se3_laser.rotation * Vector3::x();
        let emitter = rig_se3_laser.translation.vector;
        // On the emitter's side of the axis; an emitter on the axis keeps the laser's +x.
        if normal.x * emitter.x + normal.y * emitter.y < 0.0 {
            normal = -normal;
        }
        out.push(Pair {
            camera: c.id.clone(),
            laser: l.id.clone(),
            camera_se3_rig: rig_se3_projection.inverse(),
            model,
            principal: Point2::new(params.intrinsics.cx, params.intrinsics.cy),
            size: c.resolution.map(f64::from),
            laser_se3_rig: rig_se3_laser.inverse(),
            normal,
            offset: normal.dot(&emitter),
            half_angle: l.fan_half_angle,
            length: l.fan_length,
        });
    }
    Ok(out)
}

impl Pair {
    /// The laser's line on `z = h`: a point of it (the nearest to the axis) and its direction.
    /// `None` for a plane normal to the axis.
    fn line(&self, h: f64) -> Option<(Point3<f64>, Vector3<f64>)> {
        let n = self.normal;
        let across = libm::hypot(n.x, n.y);
        if across < 1e-9 {
            return None;
        }
        let d = (self.offset - n.z * h) / across;
        let (ax, ay) = (n.x / across, n.y / across);
        Some((Point3::new(ax * d, ay * d, h), Vector3::new(-ay, ax, 0.0)))
    }

    /// The line's signed distance from the axis on `z = h`, and its unit normal there.
    fn trace(&self, h: f64) -> Option<(Vector2<f64>, f64)> {
        let (p, _) = self.line(h)?;
        let across = libm::hypot(self.normal.x, self.normal.y);
        let a = Vector2::new(self.normal.x / across, self.normal.y / across);
        Some((a, a.x * p.x + a.y * p.y))
    }

    fn project(&self, p: &Point3<f64>) -> Option<Point2<f64>> {
        let q = self.camera_se3_rig * p;
        if q.z <= 0.0 {
            return None;
        }
        self.model.project_point_c(&q.coords)
    }

    fn in_image(&self, px: &Point2<f64>) -> bool {
        (0.0..=self.size[0]).contains(&px.x) && (0.0..=self.size[1]).contains(&px.y)
    }

    fn lit(&self, p: &Point3<f64>) -> bool {
        let q = self.laser_se3_rig * p;
        q.z > 0.0
            && libm::atan2(q.y.abs(), q.z) <= self.half_angle
            && libm::hypot(q.y, q.z) <= self.length
    }

    fn stripe(&self, h: f64, step: f64) -> Option<StripeAt> {
        let (p0, dir) = self.line(h)?;
        let at = |s: f64| p0 + dir * s;
        let miss = |s: f64| self.project(&at(s)).map(|px| (px - self.principal).norm());
        // A coarse scan for the point nearest the principal point, and the lit columns.
        let steps = (2.0 * HALF_LINE_M / step) as i64;
        let mut best: Option<(f64, f64)> = None;
        let mut columns: Option<[f64; 2]> = None;
        for k in 0..=steps {
            let s = -HALF_LINE_M + k as f64 * step;
            let p = at(s);
            let Some(px) = self.project(&p) else { continue };
            let d = (px - self.principal).norm();
            if best.is_none_or(|(_, b)| d < b) {
                best = Some((s, d));
            }
            if self.in_image(&px) && self.lit(&p) {
                columns =
                    Some(columns.map_or([px.x, px.x], |[lo, hi]| [lo.min(px.x), hi.max(px.x)]));
            }
        }
        let (mut s, _) = best?;
        // Golden-section refinement between the scan's neighbours.
        let (mut lo, mut hi) = (s - step, s + step);
        let g = 0.5 * (libm::sqrt(5.0) - 1.0);
        for _ in 0..60 {
            let (a, b) = (hi - g * (hi - lo), lo + g * (hi - lo));
            match (miss(a), miss(b)) {
                (Some(fa), Some(fb)) if fa < fb => hi = b,
                (Some(_), Some(_)) => lo = a,
                _ => break,
            }
        }
        if let Some(mid) = Some(0.5 * (lo + hi)).filter(|m| miss(*m).is_some()) {
            s = mid;
        }
        let p = at(s);
        let pixel = self.project(&p)?;
        let ds = 1e-5;
        let tangent = self.project(&at(s + ds))? - self.project(&at(s - ds))?;
        let mut angle = libm::atan2(tangent.y, tangent.x);
        if angle > std::f64::consts::FRAC_PI_2 {
            angle -= std::f64::consts::PI;
        } else if angle <= -std::f64::consts::FRAC_PI_2 {
            angle += std::f64::consts::PI;
        }
        let ray = (self.camera_se3_rig.inverse() * Point3::origin() - p).normalize();
        Some(StripeAt {
            height_m: h,
            pixel: [pixel.x, pixel.y],
            angle_rad: angle,
            visible: self.in_image(&pixel) && self.lit(&p),
            triangulation_rad: libm::asin(ray.dot(&self.normal).abs().min(1.0)),
            lit_columns: columns,
        })
    }
}

/// The polygon of `pairs`' lines on `z = h`.
fn polygon(pairs: &[Pair], h: f64) -> Option<PolygonAt> {
    if pairs.len() < 3 {
        return None;
    }
    let mut lines: Vec<(Vector2<f64>, f64)> =
        pairs.iter().map(|p| p.trace(h)).collect::<Option<_>>()?;
    lines.sort_by(|a, b| libm::atan2(a.0.y, a.0.x).total_cmp(&libm::atan2(b.0.y, b.0.x)));
    let n = lines.len();
    let mut vertices = Vec::with_capacity(n);
    for i in 0..n {
        let ((a, c), (b, d)) = (lines[i], lines[(i + 1) % n]);
        let det = a.x * b.y - a.y * b.x;
        if det.abs() < 1e-9 {
            return None;
        }
        vertices.push(Vector2::new(
            (c * b.y - d * a.y) / det,
            (a.x * d - b.x * c) / det,
        ));
    }
    let sides: Vec<f64> = (0..n)
        .map(|i| (vertices[(i + 1) % n] - vertices[i]).norm())
        .collect();
    let mean = sides.iter().sum::<f64>() / n as f64;
    let (lo, hi) = sides.iter().fold((f64::INFINITY, 0.0_f64), |(lo, hi), s| {
        (lo.min(*s), hi.max(*s))
    });
    let centre = vertices.iter().sum::<Vector2<f64>>() / n as f64;
    Some(PolygonAt {
        height_m: h,
        inradius_m: lines.iter().map(|l| l.1).sum::<f64>() / n as f64,
        side_spread: if mean > 0.0 { (hi - lo) / mean } else { 0.0 },
        centre_offset_m: centre.norm(),
    })
}

/// The assembly of the rig `design` expands to, on the planes `z = h` of `heights_m` (module
/// docs).
///
/// # Errors
///
/// [`Error::InvalidInput`] for a design that does not validate as a library item's rig would, a
/// camera that does not build, or a laser on a frame the rig does not have; as
/// [`derive()`] for a camera's optics.
pub fn check(design: &RigDesign, heights_m: &[f64]) -> Result<Assembly> {
    design
        .layout
        .validate()
        .map_err(|e| invalid(e.to_string()))?;
    let (cameras, lasers) = design.expand(RIG);
    check_units(&cameras, &lasers, heights_m)
}

/// As [`check`], for cameras and lasers already expanded in a rig frame named `rig` (a laser's
/// parent is `rig` or one of the cameras).
///
/// # Errors
///
/// As [`check`].
pub fn check_units(
    cameras: &[CameraSpec],
    lasers: &[LaserSpec],
    heights_m: &[f64],
) -> Result<Assembly> {
    measure(cameras, lasers, heights_m, LINE_STEP_M)
}

fn measure(
    cameras: &[CameraSpec],
    lasers: &[LaserSpec],
    heights_m: &[f64],
    step: f64,
) -> Result<Assembly> {
    let pairs = pairs(cameras, lasers)?;
    Ok(Assembly {
        pairs: pairs
            .iter()
            .map(|p| PairCheck {
                camera: p.camera.clone(),
                laser: p.laser.clone(),
                stripes: heights_m
                    .iter()
                    .filter_map(|h| p.stripe(*h, step))
                    .collect(),
            })
            .collect(),
        polygons: heights_m
            .iter()
            .filter_map(|h| polygon(&pairs, *h))
            .collect(),
    })
}

/// The heights between `near_m` and `far_m` (both included) over which every pair's stripe is
/// visible, scanned in steps of `step_m`: the longest run, `None` when no height has them all.
///
/// # Errors
///
/// As [`check`].
pub fn visible_range(
    design: &RigDesign,
    near_m: f64,
    far_m: f64,
    step_m: f64,
) -> Result<Option<[f64; 2]>> {
    if !(step_m > 0.0 && far_m >= near_m) {
        return Err(invalid(
            "a height scan needs far ≥ near and a positive step".into(),
        ));
    }
    let n = ((far_m - near_m) / step_m).round() as usize;
    let heights: Vec<f64> = (0..=n).map(|k| near_m + k as f64 * step_m).collect();
    design
        .layout
        .validate()
        .map_err(|e| invalid(e.to_string()))?;
    let (cameras, lasers) = design.expand(RIG);
    let assembly = measure(&cameras, &lasers, &heights, COARSE_STEP_M)?;
    let all = |h: f64| {
        !assembly.pairs.is_empty()
            && assembly.pairs.iter().all(|p| {
                p.stripes
                    .iter()
                    .any(|s| s.height_m.to_bits() == h.to_bits() && s.visible)
            })
    };
    let mut best: Option<[f64; 2]> = None;
    let mut run: Option<[f64; 2]> = None;
    for h in heights {
        run = if all(h) {
            Some(run.map_or([h, h], |[lo, _]| [lo, h]))
        } else {
            None
        };
        if let Some(r) = run
            && best.is_none_or(|b| r[1] - r[0] > b[1] - b[0])
        {
            best = Some(r);
        }
    }
    Ok(best)
}
