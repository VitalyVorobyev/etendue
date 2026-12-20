/**
 * The walls of an enclosure (`EnclosureSpec`, etendue-scene's `enclosure.rs`) as quads, in the
 * enclosure's own frame: origin at the centre of the floor's inner surface, +Z to the ceiling,
 * interior |x| ≤ sx/2, |y| ≤ sy/2, 0 ≤ z ≤ sz.
 */

import type { CellPatches, EnclosureSpec } from "@etendue/wasm";

export type FaceName = "x_min" | "x_max" | "y_min" | "y_max" | "floor" | "ceiling";

/** One present face: a rectangle of the cell's interior surface. */
export interface WallFace {
  name: FaceName;
  /** Centre, in the enclosure frame (m). */
  centre: [number, number, number];
  /** Unit normal pointing into the cell. */
  normal: [number, number, number];
  /** Extent along the face's two in-plane axes `[u, v]` (m): `u` is y on an x face and x on the others, `v = normal × u`. */
  size: [number, number];
  /** The in-plane axis `u`, a unit vector. */
  u: [number, number, number];
  /** Diffuse reflectance of the face. */
  reflectance: number;
}

/** The six faces, in the document's order. */
export const FACE_NAMES: readonly FaceName[] = ["x_min", "x_max", "y_min", "y_max", "floor", "ceiling"];

/** The faces that are not open, with their centre, inward normal, size and reflectance. */
export function wallFaces(e: EnclosureSpec): WallFace[] {
  const [sx, sy, sz] = e.size_m;
  const geometry: Record<FaceName, Pick<WallFace, "centre" | "normal" | "size" | "u">> = {
    x_min: { centre: [-sx / 2, 0, sz / 2], normal: [1, 0, 0], size: [sy, sz], u: [0, 1, 0] },
    x_max: { centre: [sx / 2, 0, sz / 2], normal: [-1, 0, 0], size: [sy, sz], u: [0, 1, 0] },
    y_min: { centre: [0, -sy / 2, sz / 2], normal: [0, 1, 0], size: [sx, sz], u: [1, 0, 0] },
    y_max: { centre: [0, sy / 2, sz / 2], normal: [0, -1, 0], size: [sx, sz], u: [1, 0, 0] },
    floor: { centre: [0, 0, 0], normal: [0, 0, 1], size: [sx, sy], u: [1, 0, 0] },
    ceiling: { centre: [0, 0, sz], normal: [0, 0, -1], size: [sx, sy], u: [1, 0, 0] },
  };
  const out: WallFace[] = [];
  for (const name of FACE_NAMES) {
    const face = e.faces?.[name];
    if (face?.type === "open") continue;
    out.push({ name, ...geometry[name], reflectance: face?.type === "matte" ? face.reflectance : e.reflectance });
  }
  return out;
}

/** What the Reflections strip adds to its note while the enclosure's walls are not solved. */
export const ENCLOSURE_NOTE = "the enclosure's walls are not judged until the cell is solved";

/** A face's patches as triangles: positions (enclosure frame, m) and each vertex's radiance. */
export interface PatchMesh {
  name: FaceName;
  positions: Float32Array;
  radiance: Float32Array;
}

/**
 * The faces of `e` that are not open, each cut into the solve's patches (`patches`, the kernel's
 * `cellPatches`), two triangles a patch wound to face into the cell, each vertex carrying its
 * patch's radiance (W/(m²·sr)). A face the solve does not have is left out.
 */
export function patchMeshes(e: EnclosureSpec, patches: CellPatches): PatchMesh[] {
  const lo = [-e.size_m[0] / 2, -e.size_m[1] / 2, 0];
  const out: PatchMesh[] = [];
  for (const { name } of wallFaces(e)) {
    const face = patches.faces.find((f) => f.face === name);
    if (!face) continue;
    const at = FACE_NAMES.indexOf(name);
    const axis = at >> 1;
    const [u, v] = axis === 0 ? [1, 2] : axis === 1 ? [0, 2] : [0, 1];
    const plane = lo[axis]! + (at % 2 === 1 ? e.size_m[axis]! : 0);
    // The triangles (a, b, c) face e_u × e_v; flip them where that is not into the cell.
    const along = axis === 1 ? -1 : 1;
    const inward = at % 2 === 1 ? -1 : 1;
    const flip = along !== inward;
    const [nu, nv] = face.divisions;
    const [du, dv] = [e.size_m[u]! / nu, e.size_m[v]! / nv];
    const positions = new Float32Array(nu * nv * 18);
    const radiance = new Float32Array(nu * nv * 6);
    const point = (iu: number, iv: number) => {
      const p = [0, 0, 0];
      p[axis] = plane;
      p[u] = lo[u]! + iu * du;
      p[v] = lo[v]! + iv * dv;
      return p;
    };
    let k = 0;
    for (let iv = 0; iv < nv; iv++) {
      for (let iu = 0; iu < nu; iu++) {
        const [a, b, c, d] = [point(iu, iv), point(iu + 1, iv), point(iu + 1, iv + 1), point(iu, iv + 1)];
        const tris = flip ? [a, c, b, a, d, c] : [a, b, c, a, c, d];
        const l = face.radiance[iv * nu + iu] ?? 0;
        for (const p of tris) {
          positions.set(p, 3 * k);
          radiance[k++] = l;
        }
      }
    }
    out.push({ name, positions, radiance });
  }
  return out;
}
