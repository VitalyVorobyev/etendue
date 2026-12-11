//! The targets of a render job: each one's surface as triangles of ink or paper.

use etendue_scene::TargetGeometry;
use serde::{Deserialize, Serialize};

use super::TARGET_PASS_INDEX;
use crate::Result;
use crate::target_mesh::geometry_mesh;

/// A target surface, built by the script in its frame from triangles, ink or
/// paper ([`crate::target_mesh`]).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobTarget {
    /// Object name.
    pub id: String,
    /// Frame it moves with.
    pub frame: String,
    /// Vertex positions in the frame, metres.
    pub positions: Vec<[f64; 3]>,
    /// Triangles (counter-clockwise from outside).
    pub triangles: Vec<[u32; 3]>,
    /// Per triangle: ink (`true`) or paper.
    pub dark: Vec<bool>,
    /// Object-index pass value.
    pub pass_index: u32,
}

impl JobTarget {
    /// The job entry of target `id`, drawn at frame `frame`.
    ///
    /// # Errors
    ///
    /// As [`geometry_mesh`].
    pub fn new(id: &str, frame: &str, geometry: &TargetGeometry) -> Result<Self> {
        let mesh = geometry_mesh(geometry)?;
        Ok(Self {
            id: id.to_owned(),
            frame: frame.to_owned(),
            positions: mesh.positions,
            triangles: mesh.triangles,
            dark: mesh.dark,
            pass_index: TARGET_PASS_INDEX,
        })
    }
}
