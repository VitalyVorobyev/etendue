/**
 * Where a robot's livery lies on a link mesh that carries one material: found from the mesh's
 * geometry about the link's joint axes (`lighting/urdfAxes.ts`), for the view's shader to colour
 * per fragment (`lighting/surfaceShader.ts`).
 *
 * - An end cap is a flat disc closing a joint housing: at either end of a joint axis, the faces
 *   facing out along it within a mm of the housing's outermost point, round enough (their area at
 *   least half the disc's of their radius) and 20 mm or more in radius.
 * - A tube is the run between two parallel joint axes of one link; a sleeve band lies on the tube
 *   where it meets each housing, the radius stepping up by more than {@link HOUSING_STEP}.
 * - The flange is the last stretch of the flange link toward the tool.
 */

import type { BandRegion, CapRegion, FlangeRegion, LiveryRegions } from "./surfaceShader";
import type { Axis, V } from "./urdfAxes";

/** How far from a joint axis (m) a housing's geometry is looked for. */
const NEAR_AXIS = 0.12;
/** The smallest end cap's radius, m. */
const MIN_CAP = 0.02;
/** How far behind its outermost point (m) a cap face may lie: caps have lips and shallow domes. */
export const FACE_DEPTH = 0.0025;
/** The radius step (m) where a tube meets a housing. */
export const HOUSING_STEP = 0.005;
/** The bin (m) a tube's radius is followed in. */
const BIN = 0.002;

const sub = (a: V, b: V): V => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const dot = (a: V, b: V) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const scale = (a: V, k: number): V => [a[0] * k, a[1] * k, a[2] * k];
const add = (a: V, b: V): V => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const cross = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const norm = (a: V) => Math.hypot(a[0], a[1], a[2]);

/** A mesh's triangles: corner positions, read through the index when there is one. */
export interface Triangles {
  count: number;
  corner: (t: number, k: 0 | 1 | 2) => V;
}

export function triangles(positions: ArrayLike<number>, index: ArrayLike<number> | null): Triangles {
  const at = (i: number): V => [positions[3 * i]!, positions[3 * i + 1]!, positions[3 * i + 2]!];
  return index
    ? { count: Math.floor(index.length / 3), corner: (t, k) => at(index[3 * t + k]!) }
    : { count: Math.floor(positions.length / 9), corner: (t, k) => at(3 * t + k) };
}

/** Axial and radial coordinates of `p` about the line through `o` along unit `d`. */
function cylindrical(p: V, o: V, d: V): [number, number] {
  const q = sub(p, o);
  const s = dot(q, d);
  return [s, norm(sub(q, scale(d, s)))];
}

/** The end cap at the `d` end of the axis through `o`, or null when that end is not a disc. */
export function findCap(tris: Triangles, o: V, d: V): CapRegion | null {
  let end = -Infinity;
  for (let t = 0; t < tris.count; t++) {
    for (const k of [0, 1, 2] as const) {
      const [s, r] = cylindrical(tris.corner(t, k), o, d);
      if (r < NEAR_AXIS && s > end) end = s;
    }
  }
  if (!Number.isFinite(end)) return null;
  let radius = 0;
  let area = 0;
  for (let t = 0; t < tris.count; t++) {
    const a = tris.corner(t, 0);
    const n = cross(sub(tris.corner(t, 1), a), sub(tris.corner(t, 2), a));
    const twice = norm(n);
    // Facing along the axis either way: exported windings are not always outward.
    if (twice === 0 || Math.abs(dot(n, d)) / twice < 0.95) continue;
    let inFace = true;
    let rMax = 0;
    for (const k of [0, 1, 2] as const) {
      const [s, r] = cylindrical(tris.corner(t, k), o, d);
      if (s < end - FACE_DEPTH || r > NEAR_AXIS) inFace = false;
      rMax = Math.max(rMax, r);
    }
    if (!inFace) continue;
    area += twice / 2;
    radius = Math.max(radius, rMax);
  }
  if (radius < MIN_CAP || area < 0.5 * Math.PI * radius * radius) return null;
  return { origin: o, dir: d, end, radius };
}

/**
 * The sleeve bands of the tube between the parallel axes `a` and `b` (null when they are not
 * parallel or under 0.2 m apart), each `width` wide.
 */
export function findBands(tris: Triangles, a: Axis, b: Axis, width: number): BandRegion[] {
  if (Math.abs(dot(a.dir, b.dir)) < 0.99) return [];
  const gap = sub(b.origin, a.origin);
  const along = sub(gap, scale(a.dir, dot(gap, a.dir)));
  const length = norm(along);
  if (length < 0.2) return [];
  const t = scale(along, 1 / length);
  // Points along every edge, a bin apart: a CAD tube is long triangles with no corner mid-run.
  const points: V[] = [];
  for (let i = 0; i < tris.count; i++) {
    for (const [k0, k1] of [
      [0, 1],
      [1, 2],
      [2, 0],
    ] as const) {
      const p = tris.corner(i, k0);
      const e = sub(tris.corner(i, k1), p);
      const steps = Math.max(1, Math.ceil(norm(e) / BIN));
      for (let n = 0; n < steps; n++) points.push(add(p, scale(e, n / steps)));
    }
  }
  // The tube's line: through the centroid of its middle third.
  const mid = points.filter((p) => {
    const s = dot(sub(p, a.origin), t);
    return s > 0.35 * length && s < 0.65 * length;
  });
  if (mid.length < 12) return [];
  const m = scale(mid.reduce(add, [0, 0, 0] as V), 1 / mid.length);
  const origin = sub(m, scale(t, dot(sub(m, a.origin), t)));
  // The largest radius in each bin along the tube.
  const bins = Math.ceil(length / BIN);
  const rMax = new Float64Array(bins).fill(-1);
  for (const p of points) {
    const [s, r] = cylindrical(p, origin, t);
    const j = Math.floor(s / BIN);
    if (j >= 0 && j < bins && r < NEAR_AXIS) rMax[j] = Math.max(rMax[j]!, r);
  }
  const middle = Math.floor(bins / 2);
  // Walk out from the middle to where the radius steps up into a housing.
  const walk = (step: 1 | -1): { at: number; radius: number } | null => {
    let radius = rMax[middle]!;
    for (let j = middle + step; j >= 0 && j < bins; j += step) {
      const r = rMax[j]!;
      if (r < 0) continue;
      if (r > radius + HOUSING_STEP) return { at: (step === 1 ? j : j + 1) * BIN, radius };
      radius = r;
    }
    return null;
  };
  const bands: BandRegion[] = [];
  const low = walk(-1);
  const high = walk(1);
  if (low) bands.push({ origin, dir: t, radius: low.radius, from: low.at, to: low.at + width, width, ends: 1 });
  if (high) bands.push({ origin, dir: t, radius: high.radius, from: high.at - width, to: high.at, width, ends: 2 });
  return bands;
}

/** The flange: the last `length` (m) of the mesh along the tool axis, within its radius there. */
export function findFlange(tris: Triangles, tool: Axis, length: number): FlangeRegion | null {
  let end = -Infinity;
  for (let i = 0; i < tris.count; i++) {
    for (const k of [0, 1, 2] as const) end = Math.max(end, cylindrical(tris.corner(i, k), tool.origin, tool.dir)[0]);
  }
  if (!Number.isFinite(end)) return null;
  const from = end - length;
  let radius = 0;
  for (let i = 0; i < tris.count; i++) {
    for (const k of [0, 1, 2] as const) {
      const [s, r] = cylindrical(tris.corner(i, k), tool.origin, tool.dir);
      if (s >= from && r < NEAR_AXIS) radius = Math.max(radius, r);
    }
  }
  return radius > 0 ? { origin: tool.origin, dir: tool.dir, from, radius: radius + 0.001 } : null;
}

/** Whether caps `a` and `b` are one face: the same line, direction and plane (a joint listed twice). */
function sameFace(a: CapRegion, b: CapRegion): boolean {
  if (dot(a.dir, b.dir) < 0.99) return false;
  const pa = add(a.origin, scale(a.dir, a.end));
  const pb = add(b.origin, scale(b.dir, b.end));
  const apart = sub(pa, pb);
  return Math.abs(dot(apart, a.dir)) < 0.002 && norm(sub(apart, scale(a.dir, dot(apart, a.dir)))) < 0.005;
}

/** How a livery is laid out: the sleeves' width and the flange's length (m). */
export interface LiveryLayout {
  bandWidth: number;
  flangeLength: number;
}

/**
 * The livery of one link mesh: caps at both ends of each of its joint axes (none facing down out
 * of the base link, which stands on its mounting), sleeve bands on its tubes, and its flange when
 * it carries the tool.
 */
export function liveryRegions(
  tris: Triangles,
  axes: readonly Axis[],
  tool: Axis | null,
  layout: LiveryLayout,
  base = false,
): LiveryRegions {
  const caps: CapRegion[] = [];
  for (const axis of axes) {
    for (const sign of [1, -1]) {
      const d = scale(axis.dir, sign);
      if (base && d[2] < -0.9) continue;
      if (tool && dot(d, tool.dir) > 0.9) continue;
      const cap = findCap(tris, axis.origin, d);
      if (cap && !caps.some((c) => sameFace(c, cap))) caps.push(cap);
    }
  }
  const bands: BandRegion[] = [];
  for (let i = 0; i < axes.length; i++) {
    for (let j = i + 1; j < axes.length; j++) bands.push(...findBands(tris, axes[i]!, axes[j]!, layout.bandWidth));
  }
  return { caps, bands, flange: tool ? findFlange(tris, tool, layout.flangeLength) : null };
}
