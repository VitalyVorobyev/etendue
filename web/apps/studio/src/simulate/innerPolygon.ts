/**
 * The polygon a set of lines encloses about the origin (the laser hexagon's inner polygon): the
 * intersection of the half-planes on the origin's side of each line, with which line each side
 * lies on. A ring of lasers aimed inward closes one side per laser around the rig's axis; when a
 * line passes through the axis, the lines leave it open, or a line bounds no side, there is no
 * such polygon and the reason says why.
 */

import { type Line2, lineOffset } from "../scene/laserGeometry";

type P2 = [number, number];

export type InnerPolygon =
  | {
      ok: true;
      /** Vertices, in order around the origin. */
      vertices: P2[];
      /** The line each side `vertices[i] → vertices[i + 1]` lies on (an index into the lines). */
      sides: number[];
      /** Each line's distance from the origin, and the nearest (the inscribed circle's radius). */
      distances: number[];
      inner: number;
    }
  | { ok: false; reason: string };

/** Clip `poly` (each vertex with the line its outgoing side lies on) by `n·x ≤ d`, side `label`. */
function clip(poly: { p: P2; side: number }[], n: P2, d: number, label: number): { p: P2; side: number }[] {
  const out: { p: P2; side: number }[] = [];
  const f = (p: P2) => n[0] * p[0] + n[1] * p[1] - d;
  for (let i = 0; i < poly.length; i++) {
    const a = poly[i]!;
    const b = poly[(i + 1) % poly.length]!;
    const fa = f(a.p);
    const fb = f(b.p);
    const cut = (): P2 => {
      const t = fa / (fa - fb);
      return [a.p[0] + t * (b.p[0] - a.p[0]), a.p[1] + t * (b.p[1] - a.p[1])];
    };
    if (fa <= 0) {
      out.push(a);
      if (fb > 0) out.push({ p: cut(), side: label });
    } else if (fb <= 0) {
      out.push({ p: cut(), side: a.side });
    }
  }
  return out;
}

/** The polygon `lines` enclose about the origin, if they close one with a side on every line. */
export function innerPolygon(lines: readonly Line2[]): InnerPolygon {
  if (lines.length < 3) return { ok: false, reason: "Fewer than three laser lines on the target" };
  const distances = lines.map((l) => Math.abs(lineOffset(l)));
  const far = Math.max(...distances);
  if (Math.min(...distances) < 1e-6 * Math.max(far, 1e-3)) {
    return { ok: false, reason: "A laser line passes through the rig axis" };
  }
  // A square far beyond every line, its sides labelled −1: one left means the lines leave it open.
  const big = 100 * far;
  let poly: { p: P2; side: number }[] = [
    { p: [-big, -big], side: -1 },
    { p: [big, -big], side: -1 },
    { p: [big, big], side: -1 },
    { p: [-big, big], side: -1 },
  ];
  lines.forEach((l, i) => {
    // The normal pointing away from the origin: the origin keeps n·x ≤ d.
    let n: P2 = [-l.dir[1], l.dir[0]];
    let d = n[0] * l.point[0] + n[1] * l.point[1];
    if (d < 0) {
      n = [-n[0], -n[1]];
      d = -d;
    }
    poly = clip(poly, n, d, i);
  });
  if (poly.some((v) => v.side < 0)) return { ok: false, reason: "The laser lines do not close around the rig axis" };
  const sides = poly.map((v) => v.side);
  const missing = lines.findIndex((_, i) => !sides.includes(i));
  if (missing >= 0 || new Set(sides).size !== sides.length) {
    return { ok: false, reason: "Not every laser line bounds the polygon around the axis" };
  }
  return { ok: true, vertices: poly.map((v) => v.p), sides, distances, inner: Math.min(...distances) };
}
