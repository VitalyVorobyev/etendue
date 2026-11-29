//! Self-occlusion (P22a): whether a mesh of the scene — a robot link or a part — is between a
//! camera and a target point.
//!
//! The meshes are the ones the renderer draws (`etendue render`'s job meshes: every robot link's
//! visual GLB from `tools/robot-assets`, every scene part's GLB), each fixed in its frame of the
//! frame tree (`<robot>/<link>`, or the part's id). Testing the very triangles Blender draws makes
//! the analytic ground truth agree with the renders up to how a pixel samples an edge; collision
//! hulls or capsules would be cheaper and wrong by their padding (centimetres on a UR5e).
//!
//! A point is **blocked** when the open segment from the camera's projection centre (its entrance
//! pupil: the resolved scene's camera pose, never offset here) to the point crosses a triangle,
//! [`END_TOLERANCE_M`] from either end excepted; a laser-stripe point also when the segment from
//! the laser's origin does. Both faces of a triangle block. Each mesh has a bounding-volume
//! hierarchy, built once; a query transforms the segment into the mesh's frame.
//!
//! The host reads the files ([`Occluder::from_glb`] parses bytes). Everything is `+ − × ÷` and
//! comparisons, so the answer is the same natively and in wasm.

mod bvh;
pub mod glb;

use nalgebra::{Isometry3, Point3};

use crate::Result;
use crate::gt::{BoardPoint, GtPoint, Occlusion};
use bvh::Bvh;

/// How close to either end of a sight line a crossing is ignored, metres: a point on a mesh's
/// surface (a board held against a flange) is not hidden by that surface.
pub const END_TOLERANCE_M: f64 = 1e-6;

/// A triangle mesh fixed in a frame of the scene.
#[derive(Clone, Debug)]
pub struct Occluder {
    frame: String,
    bvh: Bvh,
}

impl Occluder {
    /// `triangles` (metres, in `frame`) attached to `frame`.
    #[must_use]
    pub fn new(frame: impl Into<String>, triangles: &[[Point3<f64>; 3]]) -> Self {
        Self {
            frame: frame.into(),
            bvh: Bvh::new(triangles),
        }
    }

    /// The triangles of the GLB `bytes` attached to `frame` (see [`glb::triangles`]).
    ///
    /// # Errors
    ///
    /// As [`glb::triangles`].
    pub fn from_glb(frame: impl Into<String>, bytes: &[u8]) -> Result<Self> {
        Ok(Self::new(frame, &glb::triangles(bytes)?))
    }

    /// The frame it is fixed in.
    #[must_use]
    pub fn frame(&self) -> &str {
        &self.frame
    }

    /// Its triangles (degenerate ones dropped).
    #[must_use]
    pub fn triangle_count(&self) -> usize {
        self.bvh.len()
    }
}

/// The scene's occluding meshes. Empty, nothing is ever blocked.
#[derive(Clone, Debug, Default)]
pub struct Occluders {
    list: Vec<Occluder>,
}

impl Occluders {
    /// No occluder: occlusion off.
    #[must_use]
    pub const fn none() -> Self {
        Self { list: Vec::new() }
    }

    /// Add a mesh.
    pub fn push(&mut self, occluder: Occluder) {
        self.list.push(occluder);
    }

    /// Keep only the meshes `keep` accepts.
    pub fn retain(&mut self, keep: impl FnMut(&Occluder) -> bool) {
        self.list.retain(keep);
    }

    /// Whether there is no mesh.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The meshes, in the order they were added.
    #[must_use]
    pub fn list(&self) -> &[Occluder] {
        &self.list
    }

    /// The meshes' frames, in order.
    pub fn frames(&self) -> impl Iterator<Item = &str> {
        self.list.iter().map(|o| o.frame.as_str())
    }

    /// The meshes placed in the world: `world_se3_frame(i, frame)` gives mesh `i`'s frame pose.
    ///
    /// # Errors
    ///
    /// Whatever `world_se3_frame` returns for a frame it does not know.
    pub fn posed(
        &self,
        mut world_se3_frame: impl FnMut(usize, &str) -> Result<Isometry3<f64>>,
    ) -> Result<PosedOccluders<'_>> {
        let list = self
            .list
            .iter()
            .enumerate()
            .map(|(i, o)| Ok((&o.bvh, world_se3_frame(i, &o.frame)?.inverse())))
            .collect::<Result<Vec<_>>>()?;
        Ok(PosedOccluders { list })
    }
}

/// [`Occluders`] at one instant: every mesh with its pose.
#[derive(Clone, Debug)]
pub struct PosedOccluders<'a> {
    /// Each mesh and `frame_se3_world`.
    list: Vec<(&'a Bvh, Isometry3<f64>)>,
}

impl PosedOccluders<'_> {
    /// No mesh.
    #[must_use]
    pub fn none() -> Self {
        PosedOccluders { list: Vec::new() }
    }

    /// Whether a mesh crosses the segment from `from` to `to` (world, metres), more than
    /// [`END_TOLERANCE_M`] from either end.
    #[must_use]
    pub fn blocked(&self, from: &Point3<f64>, to: &Point3<f64>) -> bool {
        let length = (to - from).norm();
        if self.list.is_empty() || length <= 2.0 * END_TOLERANCE_M {
            return false;
        }
        let (t0, t1) = (END_TOLERANCE_M / length, 1.0 - END_TOLERANCE_M / length);
        self.list.iter().any(|(bvh, frame_se3_world)| {
            let (a, b) = (frame_se3_world * from, frame_se3_world * to);
            bvh.crosses(&a.coords, &(b - a), t0, t1)
        })
    }

    /// Mark each visible point of `seen` (projections of `points`, which sit on the target at
    /// `world_se3_target`) [`Occlusion::Blocked`] when a mesh is between it and any of `eyes`
    /// (world): the camera's projection centre, and for a laser stripe also the laser's origin.
    /// Points that failed an earlier test keep their reason.
    pub fn mark(
        &self,
        seen: &mut [GtPoint],
        points: &[BoardPoint],
        world_se3_target: &Isometry3<f64>,
        eyes: &[Point3<f64>],
    ) {
        if self.list.is_empty() {
            return;
        }
        for gt in seen.iter_mut().filter(|p| p.visible()) {
            let p = world_se3_target * points[gt.point].xyz();
            if eyes.iter().any(|eye| self.blocked(eye, &p)) {
                gt.occluded = Some(Occlusion::Blocked);
            }
        }
    }
}

#[cfg(test)]
mod tests;
