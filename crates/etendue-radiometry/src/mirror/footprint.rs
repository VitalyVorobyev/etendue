//! The geometry of the mirror footprint: the target's specular plane, the part of it a camera
//! sees, the camera's entrance pupil mirrored in it, and the central projection from that mirror
//! image onto the emitter's plane.

use nalgebra::{Isometry3, Point3, Vector3};

use super::polygon::Pt;

/// Farthest the footprint reaches, in multiples of the mirrored pupil's height above the emitter:
/// a ray that runs nearly parallel to the emitter's plane is cut there.
const REACH: f64 = 1e3;

/// A plane posed in the world with in-plane axes: points `origin + x·ex + y·ey`, normal `ez`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    origin: Point3<f64>,
    ex: Vector3<f64>,
    ey: Vector3<f64>,
    ez: Vector3<f64>,
}

impl Plane {
    /// The plane through `origin` spanned by `ex` and `ey` (any lengths, not parallel): `ex`
    /// normalised, `ey` made orthogonal to it and normalised (Gram–Schmidt), the normal
    /// `ex × ey`. Points are `origin + x·ex + y·ey`.
    #[must_use]
    pub fn new(origin: Point3<f64>, ex: Vector3<f64>, ey: Vector3<f64>) -> Self {
        let ex = ex.normalize();
        let ey = (ey - ex * ex.dot(&ey)).normalize();
        Self {
            origin,
            ex,
            ey,
            ez: ex.cross(&ey),
        }
    }

    /// The plane `z = offset` of the frame `world_se3_frame`.
    #[must_use]
    pub fn of_frame(world_se3_frame: &Isometry3<f64>, offset: f64) -> Self {
        let r = world_se3_frame.rotation;
        Self {
            origin: world_se3_frame * Point3::new(0.0, 0.0, offset),
            ex: r * Vector3::x(),
            ey: r * Vector3::y(),
            ez: r * Vector3::z(),
        }
    }

    /// The point at plane coordinates `uv`.
    #[must_use]
    pub fn point(&self, uv: Pt) -> Point3<f64> {
        self.origin + uv[0] * self.ex + uv[1] * self.ey
    }

    /// The plane coordinates of `p` (its foot on the plane).
    #[must_use]
    pub fn coords(&self, p: &Point3<f64>) -> Pt {
        let d = p - self.origin;
        [d.dot(&self.ex), d.dot(&self.ey)]
    }

    /// The signed distance of `p` from the plane, positive on the side `ez` points to.
    #[must_use]
    pub fn height(&self, p: &Point3<f64>) -> f64 {
        (p - self.origin).dot(&self.ez)
    }

    /// The unit normal.
    #[must_use]
    pub fn normal(&self) -> Vector3<f64> {
        self.ez
    }

    /// The in-plane unit axes `ex`, `ey`.
    #[must_use]
    pub fn axes(&self) -> [Vector3<f64>; 2] {
        [self.ex, self.ey]
    }

    /// `p` mirrored in the plane.
    #[must_use]
    pub fn mirror(&self, p: &Point3<f64>) -> Point3<f64> {
        p - 2.0 * self.height(p) * self.ez
    }

    /// Where the ray `origin + t·dir`, `t > 0`, meets the plane.
    #[must_use]
    pub fn hit(&self, origin: &Point3<f64>, dir: &Vector3<f64>) -> Option<Point3<f64>> {
        let den = dir.dot(&self.ez);
        if den == 0.0 {
            return None;
        }
        let t = -self.height(origin) / den;
        (t > 0.0).then(|| origin + t * dir)
    }
}

/// The image's border, `per_side` samples along each side (pixel edges, integer pixel centres),
/// back-projected onto `plane`: plane coordinates, in order around the image. `pixel_ray` gives
/// the world direction of a pixel's ray from the camera at `world_se3_camera`, its projection
/// frame (distortion and sensor tilt included: etendue-core gives calibration-rs's
/// back-projection). A ray that misses the plane is put far out along its direction in the plane,
/// so the polygon still bounds everything the image sees there.
#[must_use]
pub fn field_on_plane(
    pixel_ray: &dyn Fn(Pt) -> Vector3<f64>,
    resolution: [u32; 2],
    world_se3_camera: &Isometry3<f64>,
    plane: &Plane,
    per_side: u32,
) -> Vec<Pt> {
    let (w, h) = (f64::from(resolution[0]), f64::from(resolution[1]));
    let n = per_side.max(1);
    let eye = Point3::from(world_se3_camera.translation.vector);
    let foot = plane.coords(&eye);
    let corners = [
        [-0.5, -0.5],
        [w - 0.5, -0.5],
        [w - 0.5, h - 0.5],
        [-0.5, h - 0.5],
    ];
    let mut out = Vec::with_capacity(4 * n as usize);
    for c in 0..4 {
        let (a, b) = (corners[c], corners[(c + 1) % 4]);
        for k in 0..n {
            let t = f64::from(k) / f64::from(n);
            let px = [a[0] + t * (b[0] - a[0]), a[1] + t * (b[1] - a[1])];
            let dir = pixel_ray(px);
            out.push(match plane.hit(&eye, &dir) {
                Some(p) => plane.coords(&p),
                None => {
                    let along = [dir.dot(&plane.ex), dir.dot(&plane.ey)];
                    let len = (along[0] * along[0] + along[1] * along[1])
                        .sqrt()
                        .max(1e-300);
                    [
                        foot[0] + 1e3 * along[0] / len,
                        foot[1] + 1e3 * along[1] / len,
                    ]
                }
            });
        }
    }
    out
}

/// The projection from the mirrored pupil `C′` through the specular plane onto the emitter's:
/// the target point `P` mirrors the emitter's point `S` where the line `C′P` meets the emitter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MirrorMap {
    target: Plane,
    emitter: Plane,
    mirrored: Point3<f64>,
    /// `C′`'s height above the emitter's plane.
    mirrored_height: f64,
}

impl MirrorMap {
    /// The map of a camera whose entrance pupil is `pupil`, over the specular plane `target`, onto
    /// the emitter posed at `world_se3_emitter` (emitting along its +Z). `None` when nothing can
    /// be mirrored: the pupil behind the specular plane, or its mirror image not above the
    /// emitter's plane.
    #[must_use]
    pub fn new(
        pupil: &Point3<f64>,
        target: Plane,
        world_se3_emitter: &Isometry3<f64>,
    ) -> Option<Self> {
        if target.height(pupil) <= 0.0 {
            return None;
        }
        let emitter = Plane::of_frame(world_se3_emitter, 0.0);
        let mirrored = target.mirror(pupil);
        let mirrored_height = emitter.height(&mirrored);
        (mirrored_height > 0.0).then_some(Self {
            target,
            emitter,
            mirrored,
            mirrored_height,
        })
    }

    /// The mirrored pupil `C′`.
    #[must_use]
    pub fn mirrored_pupil(&self) -> Point3<f64> {
        self.mirrored
    }

    /// The specular plane.
    #[must_use]
    pub fn target(&self) -> &Plane {
        &self.target
    }

    /// The emitter's plane.
    #[must_use]
    pub fn emitter(&self) -> &Plane {
        &self.emitter
    }

    /// The half-planes of target coordinates whose mirrored ray reaches the emitter's plane: in
    /// front of it (height `> 0`), and descending towards it (`C′` farther above it than `P`,
    /// within `REACH`). Each is `[a, b, c]`, kept where `a·x + b·y + c ≥ 0`; both are linear,
    /// since a point's height above the emitter is.
    #[must_use]
    pub fn reach(&self) -> [[f64; 3]; 2] {
        let n = self.emitter.normal();
        let (a, b) = (self.target.ex.dot(&n), self.target.ey.dot(&n));
        let h0 = self.emitter.height(&self.target.origin);
        let front = [a, b, h0 - 1e-9 * self.mirrored_height];
        let descend = [-a, -b, self.mirrored_height * (1.0 - 1.0 / REACH) - h0];
        [front, descend]
    }

    /// The emitter's point (its plane coordinates) that the target point `uv` mirrors, if the
    /// mirrored ray reaches it.
    #[must_use]
    pub fn map(&self, uv: Pt) -> Option<Pt> {
        self.map_point(&self.target.point(uv))
    }

    /// As [`MirrorMap::map`], for a world point on the specular plane.
    #[must_use]
    pub fn map_point(&self, p: &Point3<f64>) -> Option<Pt> {
        let hp = self.emitter.height(p);
        let drop = self.mirrored_height - hp;
        if hp <= 0.0 || drop <= self.mirrored_height / REACH {
            return None;
        }
        let s = self.mirrored_height / drop;
        Some(
            self.emitter
                .coords(&(self.mirrored + s * (p - self.mirrored))),
        )
    }

    /// The world point of emitter coordinates `uv`.
    #[must_use]
    pub fn emitter_point(&self, uv: Pt) -> Point3<f64> {
        self.emitter.point(uv)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nalgebra::{Translation3, UnitQuaternion};

    /// A target at `height` above the world origin facing down (its +Z along −Z), tilted `alpha`
    /// about the world x axis.
    fn target(height: f64, alpha: f64) -> Isometry3<f64> {
        Isometry3::from_parts(
            Translation3::new(0.0, 0.0, height),
            UnitQuaternion::from_axis_angle(&Vector3::x_axis(), alpha)
                * UnitQuaternion::from_axis_angle(&Vector3::x_axis(), core::f64::consts::PI),
        )
    }

    #[test]
    fn a_plane_from_its_axes_is_the_frames() {
        let pose = target(0.2, 0.3);
        let framed = Plane::of_frame(&pose, 0.0);
        let r = pose.rotation;
        // Skewed, scaled axes give back the frame's.
        let made = Plane::new(
            Point3::from(pose.translation.vector),
            3.0 * (r * Vector3::x()),
            r * Vector3::new(0.4, 2.0, 0.0),
        );
        let [ax, ay] = made.axes();
        let [bx, by] = framed.axes();
        assert!((ax - bx).norm() < 1e-15 && (ay - by).norm() < 1e-15);
        assert!((made.normal() - framed.normal()).norm() < 1e-15);
        let p = Point3::new(0.1, -0.2, 0.5);
        assert!((made.height(&p) - framed.height(&p)).abs() < 1e-15);
    }

    #[test]
    fn a_level_target_doubles_the_view_about_the_pupil() {
        // Pupil in the table's plane, a level target h above: S = 2P − C horizontally.
        let h = 0.15;
        let pupil = Point3::new(0.03, -0.02, 0.0);
        let plane = Plane::of_frame(&target(h, 0.0), 0.0);
        let map = MirrorMap::new(&pupil, plane, &Isometry3::identity()).unwrap();
        assert!((map.mirrored_pupil() - Point3::new(0.03, -0.02, 2.0 * h)).norm() < 1e-15);
        for (x, y) in [(0.0, 0.0), (0.04, 0.01), (-0.07, 0.05)] {
            let p = Point3::new(x, y, h);
            let s = map.map_point(&p).unwrap();
            assert!((s[0] - (2.0 * x - pupil.x)).abs() < 1e-15, "{s:?}");
            assert!((s[1] - (2.0 * y - pupil.y)).abs() < 1e-15, "{s:?}");
        }
    }

    #[test]
    fn a_tilt_turns_the_mirrored_axis_by_twice_its_angle() {
        // The point straight above the pupil of a target tilted α mirrors the table's point
        // h·tan 2α off the pupil: C′ = (0, −h sin 2α, h(1 + cos 2α)) for a tilt about x.
        let h = 0.12;
        for deg in [5.0_f64, 10.0, 20.0, 24.0] {
            let a = deg.to_radians();
            let plane = Plane::of_frame(&target(h, a), 0.0);
            let map = MirrorMap::new(&Point3::origin(), plane, &Isometry3::identity()).unwrap();
            let c = map.mirrored_pupil();
            let expected = Point3::new(0.0, -h * (2.0 * a).sin(), h * (1.0 + (2.0 * a).cos()));
            assert!((c - expected).norm() < 1e-15, "{deg}°: {c}");
            let s = map.map_point(&Point3::new(0.0, 0.0, h)).unwrap();
            let shift = h * (2.0 * a).tan();
            assert!(
                (s[0].abs()) < 1e-15 && (s[1].abs() - shift).abs() < 1e-14,
                "{deg}°: {s:?}"
            );
        }
    }

    #[test]
    fn the_reach_is_where_the_map_is_defined() {
        // Tilted 40°: part of the target mirrors rays that climb away from the table.
        let h = 0.1;
        let plane = Plane::of_frame(&target(h, 40f64.to_radians()), 0.0);
        let map =
            MirrorMap::new(&Point3::new(0.0, 0.0, 0.0), plane, &Isometry3::identity()).unwrap();
        let [front, descend] = map.reach();
        let inside = |l: [f64; 3], p: Pt| l[0] * p[0] + l[1] * p[1] + l[2] >= 0.0;
        for i in -20..=20 {
            for j in -20..=20 {
                let uv = [f64::from(i) * 0.02, f64::from(j) * 0.02];
                let ok = inside(front, uv) && inside(descend, uv);
                assert_eq!(ok, map.map(uv).is_some(), "{uv:?}");
            }
        }
        // A pupil behind the plane mirrors nothing.
        assert!(
            MirrorMap::new(&Point3::new(0.0, 0.0, 0.2), plane, &Isometry3::identity()).is_none()
        );
    }
}
