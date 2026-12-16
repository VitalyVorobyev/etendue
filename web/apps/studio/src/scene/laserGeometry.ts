/**
 * Where a line laser's light sheet goes: its fan cut where it meets a target or the table, the
 * stripe it draws on a planar target, and the line its plane cuts in another plane (the laser
 * hexagon, `simulate/LaserHexagon.tsx`). World coordinates, metres; a laser's sheet lies in its
 * local `x = 0` plane and opens symmetrically about +Z (`@vitavision/three`'s `LaserFan`), so its
 * plane's normal is the laser's +X.
 *
 * Plain vector algebra for drawing; the kernel's projected stripe (`EtendueScene.laserStripe`)
 * stays the reference.
 */

export type Vec3 = readonly [number, number, number];
type V3 = [number, number, number];

export const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
export const sub = (a: Vec3, b: Vec3): V3 => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const add = (a: Vec3, b: Vec3): V3 => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
const scale = (a: Vec3, k: number): V3 => [a[0] * k, a[1] * k, a[2] * k];
export const cross = (a: Vec3, b: Vec3): V3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];

/** A frame in the world: origin and unit axes. */
export interface Frame {
  origin: Vec3;
  x: Vec3;
  y: Vec3;
  z: Vec3;
}

/** A line laser in the world. */
export interface Laser {
  frame: Frame;
  /** Half the fan's opening, rad. */
  halfAngle: number;
  /** The sheet's reach along each ray, m. */
  length: number;
}

/** A planar target: its frame (pattern in local `z = 0`, facing +Z) and half extents. */
export interface PlanarTarget {
  frame: Frame;
  halfWidth: number;
  halfHeight: number;
}

/** One ray of a fan: its angle from the central ray and how far it reaches. */
export interface FanRay {
  phi: number;
  /** Distance along the ray, m. */
  reach: number;
  /** Whether it stopped on a target. */
  onTarget: boolean;
}

/** Distance along `dir` from `origin` to plane (`point`, `normal`), if ahead of the origin. */
function rayPlane(origin: Vec3, dir: Vec3, point: Vec3, normal: Vec3): number | null {
  const den = dot(normal, dir);
  if (Math.abs(den) < 1e-12) return null;
  const t = dot(normal, sub(point, origin)) / den;
  return t > 1e-9 ? t : null;
}

/** How far past the plane of the nearest target the sheet is drawn where it misses every target. */
export const RANGE_MARGIN = 1.15;

/**
 * The working range of `laser`: a little beyond the nearest target's centre (`RANGE_MARGIN`),
 * never beyond its length; its length when there is no target.
 */
export function workingRange(laser: Laser, targets: readonly PlanarTarget[]): number {
  let nearest = Infinity;
  for (const t of targets) nearest = Math.min(nearest, Math.hypot(...sub(t.frame.origin, laser.frame.origin)));
  return Number.isFinite(nearest) ? Math.min(laser.length, RANGE_MARGIN * nearest) : laser.length;
}

/**
 * The fan as `rays` rays, each cut at the first target it hits inside the target's extent (the
 * fan ends on its stripe), else where it crosses a target's plane (so the whole fan ends on the
 * stripe's line), else at the working range (`workingRange`); the table plane `z = tableZ`
 * (world) cuts any of them.
 */
export function fanReach(laser: Laser, targets: readonly PlanarTarget[], tableZ: number | null, rays = 48): FanRay[] {
  const { origin, y, z } = laser.frame;
  const range = workingRange(laser, targets);
  const out: FanRay[] = [];
  for (let i = 0; i <= rays; i++) {
    const phi = -laser.halfAngle + (2 * laser.halfAngle * i) / rays;
    const dir = add(scale(z, Math.cos(phi)), scale(y, Math.sin(phi)));
    let hit = Infinity;
    let plane = Infinity;
    for (const t of targets) {
      const d = rayPlane(origin, dir, t.frame.origin, t.frame.z);
      if (d === null) continue;
      const rel = sub(add(origin, scale(dir, d)), t.frame.origin);
      const inside = Math.abs(dot(rel, t.frame.x)) <= t.halfWidth && Math.abs(dot(rel, t.frame.y)) <= t.halfHeight;
      if (inside) hit = Math.min(hit, d);
      else plane = Math.min(plane, d);
    }
    let onTarget = hit <= laser.length;
    // On a target; else on a target's plane, as far as the sheet reaches; else the working range.
    let reach = onTarget ? hit : plane <= laser.length ? plane : range;
    if (tableZ !== null) {
      const d = rayPlane(origin, dir, [0, 0, tableZ], [0, 0, 1]);
      if (d !== null && d < reach) {
        reach = d;
        onTarget = false;
      }
    }
    out.push({ phi, reach, onTarget });
  }
  return out;
}

/** Keep the `s` in `[lo, hi]` where `k0 + k1·s ≥ 0`. */
function clipLinear(range: [number, number], k0: number, k1: number): [number, number] | null {
  let [lo, hi] = range;
  if (Math.abs(k1) < 1e-15) return k0 >= 0 ? range : null;
  const s = -k0 / k1;
  if (k1 > 0) lo = Math.max(lo, s);
  else hi = Math.min(hi, s);
  return lo < hi ? [lo, hi] : null;
}

/**
 * The stripe the laser's sheet draws on `target`: the segment where its plane meets the
 * target's, inside the target's extent, the fan's opening and its length. `null` when the
 * sheet misses the target or lies in its plane.
 */
export function stripeOnTarget(laser: Laser, target: PlanarTarget): [V3, V3] | null {
  const { frame: lf, halfAngle, length } = laser;
  const { frame: tf, halfWidth, halfHeight } = target;
  // The laser plane in target coordinates: a·x + b·y + e = 0.
  const a = dot(lf.x, tf.x);
  const b = dot(lf.x, tf.y);
  const e = dot(lf.x, sub(tf.origin, lf.origin));
  const nn = a * a + b * b;
  if (nn < 1e-12) return null;
  const p0: [number, number] = [(-e * a) / nn, (-e * b) / nn];
  const norm = Math.sqrt(nn);
  const d: [number, number] = [-b / norm, a / norm];
  let range: [number, number] | null = [-1e3, 1e3];
  // Inside the extent.
  for (const [k0, k1] of [
    [halfWidth - p0[0], -d[0]],
    [halfWidth + p0[0], d[0]],
    [halfHeight - p0[1], -d[1]],
    [halfHeight + p0[1], d[1]],
  ] as const) {
    range = range && clipLinear(range, k0, k1);
  }
  if (!range) return null;
  // P(s) = q0 + s·q1 in the world, relative to the laser's origin.
  const q0 = add(sub(tf.origin, lf.origin), add(scale(tf.x, p0[0]), scale(tf.y, p0[1])));
  const q1 = add(scale(tf.x, d[0]), scale(tf.y, d[1]));
  // Inside the fan, |atan2(y, z)| ≤ α: z·sin α ∓ y·cos α ≥ 0.
  const [ca, sa] = [Math.cos(halfAngle), Math.sin(halfAngle)];
  const [y0, y1, z0, z1] = [dot(lf.y, q0), dot(lf.y, q1), dot(lf.z, q0), dot(lf.z, q1)];
  range = clipLinear(range, z0 * sa - y0 * ca, z1 * sa - y1 * ca);
  range = range && clipLinear(range, z0 * sa + y0 * ca, z1 * sa + y1 * ca);
  if (!range) return null;
  // Within reach: |q0 + s·q1|² ≤ length² (q1 is a unit vector).
  const bq = dot(q0, q1);
  const disc = bq * bq - (dot(q0, q0) - length * length);
  if (disc <= 0) return null;
  const root = Math.sqrt(disc);
  const lo = Math.max(range[0], -bq - root);
  const hi = Math.min(range[1], -bq + root);
  if (!(lo < hi)) return null;
  return [add(lf.origin, add(q0, scale(q1, lo))), add(lf.origin, add(q0, scale(q1, hi)))];
}

/**
 * The line where the laser's plane meets the plane (`point`, `normal`): a point on it and its
 * unit direction, or `null` when the two are parallel.
 */
export function planeLine(laser: Laser, point: Vec3, normal: Vec3): { point: V3; dir: V3 } | null {
  const n1 = laser.frame.x;
  const dir = cross(n1, normal);
  const len = Math.hypot(dir[0], dir[1], dir[2]);
  if (len < 1e-9) return null;
  const u = scale(dir, 1 / len);
  // The point of both planes nearest `point`: point + α·n1⊥ within the second plane.
  const inPlane = cross(normal, u); // in the second plane, normal to the line
  const den = dot(n1, inPlane);
  const t = dot(n1, sub(laser.frame.origin, point)) / den;
  return { point: add(point, scale(inPlane, t)), dir: u };
}

/** A line in a 2-D frame: a point and a unit direction. */
export interface Line2 {
  point: [number, number];
  dir: [number, number];
}

/** Signed distance of the line from the frame's origin (positive when the origin is on its left). */
export function lineOffset(l: Line2): number {
  return l.dir[0] * l.point[1] - l.dir[1] * l.point[0];
}

/** How regular a polygon of lines about the origin is: their distances, and the spread of them. */
export function hexagonMetrics(lines: readonly Line2[]): { distances: number[]; mean: number; spread: number } {
  const distances = lines.map((l) => Math.abs(lineOffset(l)));
  if (distances.length === 0) return { distances, mean: 0, spread: 0 };
  const mean = distances.reduce((a, b) => a + b, 0) / distances.length;
  const spread = mean > 0 ? (Math.max(...distances) - Math.min(...distances)) / mean : 0;
  return { distances, mean, spread };
}

/** A world point and direction in `frame`'s coordinates, dropped onto its `xy` plane. */
export function toFrameXY(frame: Frame, point: Vec3, dir: Vec3): Line2 {
  const rel = sub(point, frame.origin);
  const d: [number, number] = [dot(dir, frame.x), dot(dir, frame.y)];
  const len = Math.hypot(d[0], d[1]) || 1;
  return { point: [dot(rel, frame.x), dot(rel, frame.y)], dir: [d[0] / len, d[1] / len] };
}

/** A frame from a column-major 4×4 matrix (three.js `Matrix4.elements`). */
export function frameOf(m: ArrayLike<number>): Frame {
  return {
    origin: [m[12]!, m[13]!, m[14]!],
    x: unit([m[0]!, m[1]!, m[2]!]),
    y: unit([m[4]!, m[5]!, m[6]!]),
    z: unit([m[8]!, m[9]!, m[10]!]),
  };
}

function unit(v: Vec3): V3 {
  const n = Math.hypot(v[0], v[1], v[2]) || 1;
  return [v[0] / n, v[1] / n, v[2] / n];
}

/** A frame from a pose (`rotation` `[x, y, z, w]`, `translation`): the rotated unit axes. */
export function frameOfPose(pose: { rotation: readonly number[]; translation: readonly number[] }): Frame {
  const [x, y, z, w] = pose.rotation as [number, number, number, number];
  // Columns of the rotation matrix of the unit quaternion.
  return {
    origin: [pose.translation[0]!, pose.translation[1]!, pose.translation[2]!],
    x: [1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)],
    y: [2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w)],
    z: [2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y)],
  };
}

/** The part of line `l` inside the square `[-h, h]²`, as two points, or `null` if it misses. */
export function clipToSquare(l: Line2, h: number): [[number, number], [number, number]] | null {
  let lo = -Infinity;
  let hi = Infinity;
  for (let a = 0; a < 2; a++) {
    const p = l.point[a]!;
    const d = l.dir[a]!;
    if (Math.abs(d) < 1e-12) {
      if (Math.abs(p) > h) return null;
      continue;
    }
    const t0 = (-h - p) / d;
    const t1 = (h - p) / d;
    lo = Math.max(lo, Math.min(t0, t1));
    hi = Math.min(hi, Math.max(t0, t1));
  }
  if (!(lo < hi)) return null;
  const at = (t: number): [number, number] => [l.point[0] + t * l.dir[0], l.point[1] + t * l.dir[1]];
  return [at(lo), at(hi)];
}

/** The fewest camera pixels a stripe is drawn across, so it never falls between pixels. */
export const STRIPE_MIN_PX = 2;

/**
 * The width a stripe is drawn at: the beam's (`beam`, m), or {@link STRIPE_MIN_PX} pixels of a
 * camera whose pixel subtends `pixelAngle` (rad) at `distance` (m), whichever is wider. A
 * wider stripe at the same power is dimmer by as much, so what a pixel collects is the same.
 */
export function stripeWidth(beam: number, pixelAngle: number, distance: number): number {
  return Math.max(beam, STRIPE_MIN_PX * pixelAngle * distance);
}

/** The radiance of a stripe of length `length` and width `width` from `power` W off a diffuse `white`. */
export function stripeRadiance(white: number, power: number, length: number, width: number): number {
  return (white * power) / (Math.PI * Math.max(length, 1e-4) * Math.max(width, 1e-6));
}

/** The power of a laser whose power the scene does not state, W. */
export const DEFAULT_LASER_POWER_W = 0.005;
