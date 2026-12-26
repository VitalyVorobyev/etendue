//! The triangles of a binary glTF (`.glb`), the files the renderer draws: robot links
//! (`tools/robot-assets`) and scene parts.
//!
//! Only what a mesh's shape needs is read: the default scene's node tree with each node's
//! transform, and every triangle primitive's `POSITION` and indices. Positions are the file's,
//! taken as metres in the frame the mesh is attached to; the glTF Y-up convention is not applied,
//! as the Blender script undoes its importer's (`convert.py`). Points and lines are skipped;
//! triangle strips and fans are expanded. Buffers outside the file (a `uri`) and sparse accessors
//! are refused. The host reads the file; this parses bytes only.

use nalgebra::{Matrix4, Point3, Quaternion, UnitQuaternion, Vector3};
use serde::Deserialize;

use crate::{Error, Result};

const MAGIC: u32 = 0x4654_6C67; // "glTF"
const CHUNK_JSON: u32 = 0x4E4F_534A;
const CHUNK_BIN: u32 = 0x004E_4942;
const FLOAT: u32 = 5126;

#[derive(Deserialize)]
struct Document {
    #[serde(default)]
    scene: Option<usize>,
    #[serde(default)]
    scenes: Vec<Scene>,
    #[serde(default)]
    nodes: Vec<Node>,
    #[serde(default)]
    meshes: Vec<Mesh>,
    #[serde(default)]
    accessors: Vec<Accessor>,
    #[serde(default, rename = "bufferViews")]
    buffer_views: Vec<BufferView>,
    #[serde(default)]
    buffers: Vec<Buffer>,
}

#[derive(Deserialize)]
struct Scene {
    #[serde(default)]
    nodes: Vec<usize>,
}

#[derive(Deserialize)]
struct Node {
    #[serde(default)]
    children: Vec<usize>,
    mesh: Option<usize>,
    matrix: Option<[f64; 16]>,
    translation: Option<[f64; 3]>,
    rotation: Option<[f64; 4]>,
    scale: Option<[f64; 3]>,
}

#[derive(Deserialize)]
struct Mesh {
    primitives: Vec<Primitive>,
}

#[derive(Deserialize)]
struct Primitive {
    attributes: Attributes,
    indices: Option<usize>,
    mode: Option<u32>,
}

#[derive(Deserialize)]
struct Attributes {
    #[serde(rename = "POSITION")]
    position: Option<usize>,
}

#[derive(Deserialize)]
struct Accessor {
    #[serde(rename = "bufferView")]
    buffer_view: Option<usize>,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "componentType")]
    component_type: u32,
    count: usize,
    #[serde(rename = "type")]
    kind: String,
    sparse: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct BufferView {
    buffer: usize,
    #[serde(default, rename = "byteOffset")]
    byte_offset: usize,
    #[serde(rename = "byteLength")]
    byte_length: usize,
    #[serde(rename = "byteStride")]
    byte_stride: Option<usize>,
}

#[derive(Deserialize)]
struct Buffer {
    uri: Option<String>,
}

fn bad(message: impl Into<String>) -> Error {
    Error::InvalidInput(format!("glb: {}", message.into()))
}

fn u32_at(bytes: &[u8], at: usize) -> Result<u32> {
    let b = bytes.get(at..at + 4).ok_or_else(|| bad("truncated file"))?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

/// Every triangle of the GLB `bytes`, in the frame its meshes are attached to (node transforms
/// applied), metres.
///
/// # Errors
///
/// [`Error::InvalidInput`] if the bytes are not a glTF 2.0 binary, a buffer lies outside the
/// file, an accessor is sparse or out of range, or a position is not three floats.
pub fn triangles(bytes: &[u8]) -> Result<Vec<[Point3<f64>; 3]>> {
    Ok(primitives(bytes)?.concat())
}

/// [`triangles`], primitive by primitive: a mesh's parts of one material, or its bodies.
///
/// # Errors
///
/// As [`triangles`].
pub fn primitives(bytes: &[u8]) -> Result<Vec<Vec<[Point3<f64>; 3]>>> {
    if u32_at(bytes, 0)? != MAGIC {
        return Err(bad("not a binary glTF (no `glTF` magic)"));
    }
    if u32_at(bytes, 4)? != 2 {
        return Err(bad(format!(
            "glTF version {} (2 is read)",
            u32_at(bytes, 4)?
        )));
    }
    let length = (u32_at(bytes, 8)? as usize).min(bytes.len());
    let mut at = 12;
    let (mut json, mut bin) = (None, None);
    while at + 8 <= length {
        let size = u32_at(bytes, at)? as usize;
        let kind = u32_at(bytes, at + 4)?;
        let body = bytes
            .get(at + 8..at + 8 + size)
            .ok_or_else(|| bad("truncated chunk"))?;
        match kind {
            CHUNK_JSON if json.is_none() => json = Some(body),
            CHUNK_BIN if bin.is_none() => bin = Some(body),
            _ => {}
        }
        at += 8 + size;
    }
    let json = json.ok_or_else(|| bad("no JSON chunk"))?;
    let doc: Document = serde_json::from_slice(json).map_err(|e| bad(e.to_string()))?;
    if doc.buffers.iter().any(|b| b.uri.is_some()) {
        return Err(bad("a buffer outside the file (`uri`) is not read"));
    }
    let reader = Reader {
        doc: &doc,
        bin: bin.unwrap_or(&[]),
    };
    let roots: Vec<usize> = match doc.scenes.get(doc.scene.unwrap_or(0)) {
        Some(scene) => scene.nodes.clone(),
        None => {
            // No scene: every node that is nobody's child.
            let children: Vec<usize> = doc.nodes.iter().flat_map(|n| n.children.clone()).collect();
            (0..doc.nodes.len())
                .filter(|i| !children.contains(i))
                .collect()
        }
    };
    let mut out = Vec::new();
    for root in roots {
        reader.node(root, &Matrix4::identity(), 0, &mut out)?;
    }
    Ok(out)
}

struct Reader<'a> {
    doc: &'a Document,
    bin: &'a [u8],
}

impl Reader<'_> {
    fn node(
        &self,
        i: usize,
        parent: &Matrix4<f64>,
        depth: usize,
        out: &mut Vec<Vec<[Point3<f64>; 3]>>,
    ) -> Result<()> {
        if depth > self.doc.nodes.len() {
            return Err(bad("the node tree has a cycle"));
        }
        let node = self
            .doc
            .nodes
            .get(i)
            .ok_or_else(|| bad(format!("no node {i}")))?;
        let world = parent * local(node);
        if let Some(m) = node.mesh {
            let mesh = self
                .doc
                .meshes
                .get(m)
                .ok_or_else(|| bad(format!("no mesh {m}")))?;
            for p in &mesh.primitives {
                let mut triangles = Vec::new();
                self.primitive(p, &world, &mut triangles)?;
                out.push(triangles);
            }
        }
        for &c in &node.children {
            self.node(c, &world, depth + 1, out)?;
        }
        Ok(())
    }

    fn primitive(
        &self,
        p: &Primitive,
        world: &Matrix4<f64>,
        out: &mut Vec<[Point3<f64>; 3]>,
    ) -> Result<()> {
        let mode = p.mode.unwrap_or(4);
        if mode < 4 {
            return Ok(()); // points and lines hide nothing
        }
        let Some(position) = p.attributes.position else {
            return Ok(());
        };
        let positions: Vec<Point3<f64>> = self
            .positions(position)?
            .into_iter()
            .map(|v| world.transform_point(&v))
            .collect();
        let indices = match p.indices {
            Some(a) => self.indices(a)?,
            None => (0..positions.len() as u32).collect(),
        };
        let vertex = |k: u32| {
            positions
                .get(k as usize)
                .copied()
                .ok_or_else(|| bad(format!("index {k} beyond {} positions", positions.len())))
        };
        let corners = |a: u32, b: u32, c: u32| Ok::<_, Error>([vertex(a)?, vertex(b)?, vertex(c)?]);
        match mode {
            4 => {
                for t in indices.as_chunks::<3>().0 {
                    out.push(corners(t[0], t[1], t[2])?);
                }
            }
            5 => {
                for t in indices.windows(3) {
                    out.push(corners(t[0], t[1], t[2])?);
                }
            }
            6 => {
                for t in indices.get(1..).unwrap_or(&[]).windows(2) {
                    out.push(corners(indices[0], t[0], t[1])?);
                }
            }
            other => return Err(bad(format!("primitive mode {other}"))),
        }
        Ok(())
    }

    /// The bytes of accessor `a`'s elements: each element's slice, `size` bytes long.
    fn elements(&self, a: usize, size: usize) -> Result<(Vec<&[u8]>, &Accessor)> {
        let accessor = self
            .doc
            .accessors
            .get(a)
            .ok_or_else(|| bad(format!("no accessor {a}")))?;
        if accessor.sparse.is_some() {
            return Err(bad(format!("accessor {a} is sparse")));
        }
        let Some(v) = accessor.buffer_view else {
            return Err(bad(format!("accessor {a} has no buffer view")));
        };
        let view = self
            .doc
            .buffer_views
            .get(v)
            .ok_or_else(|| bad(format!("no buffer view {v}")))?;
        if view.buffer != 0 {
            return Err(bad(format!("buffer {} is not the file's", view.buffer)));
        }
        let data = self
            .bin
            .get(view.byte_offset..view.byte_offset + view.byte_length)
            .ok_or_else(|| bad(format!("buffer view {v} beyond the binary chunk")))?;
        let stride = view.byte_stride.unwrap_or(size);
        let elements = (0..accessor.count)
            .map(|k| {
                let at = accessor.byte_offset + k * stride;
                data.get(at..at + size)
                    .ok_or_else(|| bad(format!("accessor {a} beyond its buffer view")))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok((elements, accessor))
    }

    fn positions(&self, a: usize) -> Result<Vec<Point3<f64>>> {
        let (elements, accessor) = self.elements(a, 12)?;
        if accessor.component_type != FLOAT || accessor.kind != "VEC3" {
            return Err(bad(format!("POSITION accessor {a} is not three floats")));
        }
        let f = |b: &[u8], k: usize| {
            f64::from(f32::from_le_bytes([
                b[4 * k],
                b[4 * k + 1],
                b[4 * k + 2],
                b[4 * k + 3],
            ]))
        };
        Ok(elements
            .iter()
            .map(|b| Point3::new(f(b, 0), f(b, 1), f(b, 2)))
            .collect())
    }

    fn indices(&self, a: usize) -> Result<Vec<u32>> {
        let component = self
            .doc
            .accessors
            .get(a)
            .ok_or_else(|| bad(format!("no accessor {a}")))?
            .component_type;
        let size = match component {
            5121 => 1,
            5123 => 2,
            5125 => 4,
            other => return Err(bad(format!("index component type {other}"))),
        };
        let (elements, _) = self.elements(a, size)?;
        Ok(elements
            .iter()
            .map(|b| match size {
                1 => u32::from(b[0]),
                2 => u32::from(u16::from_le_bytes([b[0], b[1]])),
                _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            })
            .collect())
    }
}

/// A node's transform in its parent: its `matrix`, or `T · R · S`.
fn local(node: &Node) -> Matrix4<f64> {
    if let Some(m) = node.matrix {
        return Matrix4::from_column_slice(&m);
    }
    let t = node.translation.unwrap_or([0.0; 3]);
    let [x, y, z, w] = node.rotation.unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let s = node.scale.unwrap_or([1.0; 3]);
    let r = UnitQuaternion::new_normalize(Quaternion::new(w, x, y, z)).to_homogeneous();
    Matrix4::new_translation(&Vector3::from(t))
        * r
        * Matrix4::new_nonuniform_scaling(&Vector3::from(s))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A GLB of `nodes` (JSON) over one binary chunk `bin`, with `accessors` and `views`.
    pub(crate) fn glb(json: &serde_json::Value, bin: &[u8]) -> Vec<u8> {
        let mut text = serde_json::to_vec(json).unwrap();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let mut bin = bin.to_vec();
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let mut out = Vec::new();
        out.extend(MAGIC.to_le_bytes());
        out.extend(2u32.to_le_bytes());
        out.extend(((12 + 8 + text.len() + 8 + bin.len()) as u32).to_le_bytes());
        out.extend((text.len() as u32).to_le_bytes());
        out.extend(CHUNK_JSON.to_le_bytes());
        out.extend(&text);
        out.extend((bin.len() as u32).to_le_bytes());
        out.extend(CHUNK_BIN.to_le_bytes());
        out.extend(&bin);
        out
    }

    /// A GLB holding `triangles` as one indexed triangle list, under one node with `node`'s
    /// transform fields.
    pub(crate) fn mesh_glb(triangles: &[[[f32; 3]; 3]], node: serde_json::Value) -> Vec<u8> {
        let mut bin = Vec::new();
        for t in triangles {
            for v in t {
                for c in v {
                    bin.extend(c.to_le_bytes());
                }
            }
        }
        let positions = bin.len();
        let n = 3 * triangles.len();
        for k in 0..n as u16 {
            bin.extend(k.to_le_bytes());
        }
        let mut node = node;
        node["mesh"] = serde_json::json!(0);
        glb(
            &serde_json::json!({
                "asset": { "version": "2.0" },
                "scene": 0,
                "scenes": [{ "nodes": [0] }],
                "nodes": [node],
                "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1 }] }],
                "accessors": [
                    { "bufferView": 0, "componentType": FLOAT, "count": n, "type": "VEC3" },
                    { "bufferView": 1, "componentType": 5123, "count": n, "type": "SCALAR" }
                ],
                "bufferViews": [
                    { "buffer": 0, "byteOffset": 0, "byteLength": positions },
                    { "buffer": 0, "byteOffset": positions, "byteLength": 2 * n }
                ],
                "buffers": [{ "byteLength": bin.len() }]
            }),
            &bin,
        )
    }

    #[test]
    fn reads_an_indexed_triangle_list_with_its_node_transform() {
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let plain = triangles(&mesh_glb(&[tri], serde_json::json!({}))).unwrap();
        assert_eq!(plain.len(), 1);
        assert_eq!(plain[0][1], Point3::new(1.0, 0.0, 0.0));
        // Translated by (0, 0, 2) and turned π/2 about z: x → y.
        let s = std::f64::consts::FRAC_1_SQRT_2;
        let moved = triangles(&mesh_glb(
            &[tri],
            serde_json::json!({ "translation": [0.0, 0.0, 2.0], "rotation": [0.0, 0.0, s, s] }),
        ))
        .unwrap();
        let p = moved[0][1];
        assert!((p - Point3::new(0.0, 1.0, 2.0)).norm() < 1e-15, "{p}");
        let m = triangles(&mesh_glb(
            &[tri],
            serde_json::json!({ "matrix": [2.0,0.0,0.0,0.0, 0.0,2.0,0.0,0.0, 0.0,0.0,2.0,0.0, 1.0,0.0,0.0,1.0] }),
        ))
        .unwrap();
        assert_eq!(m[0][1], Point3::new(3.0, 0.0, 0.0));
    }

    #[test]
    fn refuses_what_it_does_not_read() {
        assert!(triangles(b"not a glb at all").is_err());
        let tri = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let mut bytes = mesh_glb(&[tri], serde_json::json!({}));
        bytes.truncate(bytes.len() - 8);
        assert!(triangles(&bytes).is_err());
        let external = glb(
            &serde_json::json!({ "asset": { "version": "2.0" }, "buffers": [{ "uri": "a.bin", "byteLength": 4 }] }),
            &[],
        );
        assert!(triangles(&external).is_err());
    }
}
