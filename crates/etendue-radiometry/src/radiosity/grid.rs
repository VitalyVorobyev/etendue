//! The box and its patches: six faces, each cut into equal rectangles.
//!
//! The box's frame has its origin at the centre of the floor: the interior is
//! `|x| ≤ sx/2`, `|y| ≤ sy/2`, `0 ≤ z ≤ sz`. A face is named by the axis it is square to and
//! the end it closes; in its plane it is addressed by the two other axes, in the order x, y, z
//! (`u`, then `v`).

use nalgebra::{Point3, Vector3};

use super::form_factor::{self, Rect};

/// A face of the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoxFace {
    /// `x = −sx/2`.
    XMin,
    /// `x = +sx/2`.
    XMax,
    /// `y = −sy/2`.
    YMin,
    /// `y = +sy/2`.
    YMax,
    /// `z = 0`.
    Floor,
    /// `z = sz`.
    Ceiling,
}

impl BoxFace {
    /// The six faces, in the order of every per-face array.
    pub const ALL: [Self; 6] = [
        Self::XMin,
        Self::XMax,
        Self::YMin,
        Self::YMax,
        Self::Floor,
        Self::Ceiling,
    ];

    /// Its place in [`BoxFace::ALL`].
    #[must_use]
    pub const fn index(self) -> usize {
        self as usize
    }

    /// The axis it is square to (0 = x, 1 = y, 2 = z).
    #[must_use]
    pub const fn axis(self) -> usize {
        self.index() / 2
    }

    /// Whether it closes the axis's upper end.
    #[must_use]
    pub const fn is_max(self) -> bool {
        self.index() % 2 == 1
    }

    /// Its two in-plane axes, `u` then `v`.
    #[must_use]
    pub const fn in_plane(self) -> [usize; 2] {
        match self.axis() {
            0 => [1, 2],
            1 => [0, 2],
            _ => [0, 1],
        }
    }
}

/// One patch: a rectangle of a face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxPatch {
    /// The face it is part of.
    pub face: BoxFace,
    /// Its ranges along the face's `u` and `v` axes, box frame, metres.
    pub rect: [[f64; 2]; 2],
}

/// The box's patches.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Grid {
    pub size: [f64; 3],
    pub divisions: [usize; 3],
    /// Index of each face's first patch, and the total.
    offsets: [usize; 7],
}

impl Grid {
    pub fn new(size: [f64; 3], divisions: [usize; 3]) -> Self {
        let mut offsets = [0; 7];
        for face in BoxFace::ALL {
            let [u, v] = face.in_plane();
            offsets[face.index() + 1] = offsets[face.index()] + divisions[u] * divisions[v];
        }
        Self {
            size,
            divisions,
            offsets,
        }
    }

    pub fn len(&self) -> usize {
        self.offsets[6]
    }

    /// The lower corner of the interior.
    pub fn lo(&self) -> [f64; 3] {
        [-0.5 * self.size[0], -0.5 * self.size[1], 0.0]
    }

    /// Where `face`'s plane lies on its axis.
    pub fn plane(&self, face: BoxFace) -> f64 {
        let a = face.axis();
        self.lo()[a] + if face.is_max() { self.size[a] } else { 0.0 }
    }

    /// The inward unit normal of `face`.
    pub fn normal(face: BoxFace) -> Vector3<f64> {
        let mut n = Vector3::zeros();
        n[face.axis()] = if face.is_max() { -1.0 } else { 1.0 };
        n
    }

    /// The index of `face`'s patch `(iu, iv)`.
    pub fn index(&self, face: BoxFace, iu: usize, iv: usize) -> usize {
        self.offsets[face.index()] + iv * self.divisions[face.in_plane()[0]] + iu
    }

    pub fn patch(&self, index: usize) -> BoxPatch {
        let face = BoxFace::ALL[(0..6).find(|&f| index < self.offsets[f + 1]).unwrap_or(5)];
        let [u, v] = face.in_plane();
        let local = index - self.offsets[face.index()];
        let (iu, iv) = (local % self.divisions[u], local / self.divisions[u]);
        let range = |axis: usize, i: usize| {
            let step = self.size[axis] / self.divisions[axis] as f64;
            [
                self.lo()[axis] + step * i as f64,
                self.lo()[axis] + step * (i + 1) as f64,
            ]
        };
        BoxPatch {
            face,
            rect: [range(u, iu), range(v, iv)],
        }
    }

    pub fn area(patch: &BoxPatch) -> f64 {
        (patch.rect[0][1] - patch.rect[0][0]) * (patch.rect[1][1] - patch.rect[1][0])
    }

    /// The point of `patch` at the fractions `(s, t)` of its ranges.
    pub fn point(&self, patch: &BoxPatch, s: f64, t: f64) -> Point3<f64> {
        let [u, v] = patch.face.in_plane();
        let mut p = Point3::origin();
        p[patch.face.axis()] = self.plane(patch.face);
        p[u] = patch.rect[0][0] + s * (patch.rect[0][1] - patch.rect[0][0]);
        p[v] = patch.rect[1][0] + t * (patch.rect[1][1] - patch.rect[1][0]);
        p
    }

    pub fn corners(&self, patch: &BoxPatch) -> [Point3<f64>; 4] {
        [
            self.point(patch, 0.0, 0.0),
            self.point(patch, 1.0, 0.0),
            self.point(patch, 1.0, 1.0),
            self.point(patch, 0.0, 1.0),
        ]
    }

    /// The view factor from patch `a` to patch `b` (`form_factor`): 0 on one face.
    pub fn view_factor(&self, a: &BoxPatch, b: &BoxPatch) -> f64 {
        let (fa, fb) = (a.face, b.face);
        if fa == fb {
            return 0.0;
        }
        if fa.axis() == fb.axis() {
            return form_factor::parallel(&a.rect, &b.rect, self.size[fa.axis()]);
        }
        // Perpendicular: `x` runs along the third axis, `y` is the distance from the other's plane.
        let along = 3 - fa.axis() - fb.axis();
        let oriented = |p: &BoxPatch, other: BoxFace| -> Rect {
            let [u, _] = p.face.in_plane();
            let (line, away) = if u == along {
                (p.rect[0], p.rect[1])
            } else {
                (p.rect[1], p.rect[0])
            };
            let w = self.plane(other);
            let (d0, d1) = ((away[0] - w).abs(), (away[1] - w).abs());
            [line, [d0.min(d1), d0.max(d1)]]
        };
        form_factor::perpendicular(&oriented(a, fb), &oriented(b, fa))
    }

    /// The patch a ray from `origin` (inside the box) along `dir` leaves the box through, and
    /// the distance to it. `None` for a zero direction.
    pub fn exit(&self, origin: &Point3<f64>, dir: &Vector3<f64>) -> Option<(usize, f64)> {
        let mut best: Option<(BoxFace, f64)> = None;
        for face in BoxFace::ALL {
            let a = face.axis();
            let toward = if face.is_max() {
                dir[a] > 0.0
            } else {
                dir[a] < 0.0
            };
            if !toward {
                continue;
            }
            let t = ((self.plane(face) - origin[a]) / dir[a]).max(0.0);
            if best.is_none_or(|(_, b)| t < b) {
                best = Some((face, t));
            }
        }
        let (face, t) = best?;
        let hit = origin + dir * t;
        let [u, v] = face.in_plane();
        let cell = |axis: usize| {
            let n = self.divisions[axis];
            let f = (hit[axis] - self.lo()[axis]) / self.size[axis] * n as f64;
            (f.max(0.0) as usize).min(n - 1)
        };
        Some((self.index(face, cell(u), cell(v)), t))
    }
}
