/**
 * The walls of an enclosure (`EnclosureSpec`, etendue-scene's `enclosure.rs`) as quads, in the
 * enclosure's own frame: origin at the centre of the floor's inner surface, +Z to the ceiling,
 * interior |x| ≤ sx/2, |y| ≤ sy/2, 0 ≤ z ≤ sz.
 */

import type { EnclosureSpec } from "@etendue/wasm";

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

/** What the Reflections strip adds to its note when the scene has an enclosure. */
export const ENCLOSURE_NOTE = "the enclosure's walls are not judged";
