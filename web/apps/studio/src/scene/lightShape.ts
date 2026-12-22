/**
 * Edits of a light's shape (pure): its kind, and the sizes of each kind, kept within what a scene
 * accepts. A light keeps its power when its shape changes, so two shapes compare at equal power.
 */

import type { LightSpec } from "@etendue/wasm";

import { MIN_RING_WIDTH_M, setRingRadius } from "./edit";

export type LightShape = LightSpec["shape"];
export type ShapeType = LightShape["type"];
type Annulus = Extract<LightShape, { type: "annulus" }>;

/** The shapes, as the editor names them. */
export const SHAPES: { value: ShapeType; label: string }[] = [
  { value: "point", label: "Point or bulb" },
  { value: "spot", label: "Spot" },
  { value: "area", label: "Rectangular panel" },
  { value: "annulus", label: "Flat ring or disc" },
  { value: "indirect_annular", label: "Indirect ring (bowl)" },
];

/** The half extent of what `shape` emits from, metres; null for one without a size. */
function halfExtent(shape: LightShape): number | null {
  switch (shape.type) {
    case "point":
      return shape.radius_m > 0 ? shape.radius_m : null;
    case "spot":
      return null;
    case "area":
      return Math.max(...shape.size_m) / 2;
    default:
      return shape.outer_radius_m;
  }
}

/** `shape` as another kind, about as large where both have a size; itself when it is that kind. */
export function shapeAs(type: ShapeType, shape: LightShape): LightShape {
  if (shape.type === type) return shape;
  const half = halfExtent(shape);
  switch (type) {
    case "point":
      return { type, radius_m: Math.min(half ?? 0.05, 0.05) };
    case "spot":
      return { type, cone_angle: Math.PI / 3, blend: 0.2 };
    case "area":
      return { type, size_m: [2 * (half ?? 0.1), 2 * (half ?? 0.1)] };
    case "annulus": {
      const outer = Math.max(half ?? 0.35, 2 * MIN_RING_WIDTH_M);
      const inner = "inner_radius_m" in shape ? shape.inner_radius_m : 0;
      return { type, inner_radius_m: inner, outer_radius_m: outer };
    }
    case "indirect_annular": {
      const outer = Math.max(half ?? 0.295, 0.05);
      const inner = "inner_radius_m" in shape && shape.inner_radius_m > 0 ? shape.inner_radius_m : outer / 2;
      return {
        type,
        inner_radius_m: inner,
        outer_radius_m: outer,
        bowl_rise_m: 0.075,
        side_wall_height_m: 0.039,
        baffle_height_m: 0.071,
        reflector_albedo: 0.955,
      };
    }
  }
}

/** `ring` with soft edges of these widths, scaled to fit its width; none when both are 0. */
export function setEdges(ring: Annulus, inner: number, outer: number): Annulus {
  const { edge_taper: _old, ...hard } = ring;
  const [i, o] = [Math.max(0, inner), Math.max(0, outer)];
  if (i + o === 0) return hard;
  const width = ring.outer_radius_m - ring.inner_radius_m;
  // Just inside the width, so rounding cannot put the two widths past it.
  const fit = Math.min(1, (width * (1 - 1e-9)) / (i + o));
  return { ...hard, edge_taper: { inner_width_m: i * fit, outer_width_m: o * fit } };
}

/** `ring` with a radius changed, its soft edges kept where they still fit. */
export function setAnnulusRadius(ring: Annulus, which: "inner" | "outer", radius: number): Annulus {
  const next = setRingRadius(ring, which, radius);
  const t = ring.edge_taper;
  return t ? setEdges(next, t.inner_width_m, t.outer_width_m) : next;
}
