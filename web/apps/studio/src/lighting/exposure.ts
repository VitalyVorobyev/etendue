/**
 * The exposure the viewport and the camera previews share: the light a target receives from the
 * scene's emitters (`emitters.ts`), metered over the program's captures, so the pattern's white
 * lands at a fixed display level. A camera with a fixed exposure for its whole program, which is
 * how a calibration is shot; changing a light's power then changes the picture only when the
 * exposure is locked (`store.ts`).
 */

import type { BakedScenario, Iso3Schema, LightSpec, TargetSpec } from "@etendue/wasm";

import type { WallsAt } from "./cellLight";
import { type Emitter, type Vec3, emittersOf } from "./emitters";
import { targetOptics } from "./material";

/** The linear level (before tone mapping) a metered white is drawn at. */
export const WHITE_KEY = 0.7;

function rotate(q: readonly [number, number, number, number], v: Vec3): [number, number, number] {
  const [x, y, z, w] = q;
  // v + 2w(q×v) + 2 q×(q×v)
  const cx = y * v[2] - z * v[1];
  const cy = z * v[0] - x * v[2];
  const cz = x * v[1] - y * v[0];
  const ccx = y * cz - z * cy;
  const ccy = z * cx - x * cz;
  const ccz = x * cy - y * cx;
  return [v[0] + 2 * (w * cx + ccx), v[1] + 2 * (w * cy + ccy), v[2] + 2 * (w * cz + ccz)];
}

function apply(pose: Iso3Schema, p: Vec3): [number, number, number] {
  const r = rotate(pose.rotation, p);
  return [r[0] + pose.translation[0], r[1] + pose.translation[1], r[2] + pose.translation[2]];
}

const dot = (a: Vec3, b: Vec3) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const sub = (a: Vec3, b: Vec3): [number, number, number] => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a: Vec3, b: Vec3): [number, number, number] => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
];

/** Patches per side a rectangle is integrated over. */
const PATCHES = 6;

/**
 * Irradiance (W/m²) at `point`, on a surface facing `normal`, from `emitters` placed at
 * `pose` (light → world). A rectangle is integrated over patches; nothing is occluded.
 */
export function irradianceAt(emitters: readonly Emitter[], pose: Iso3Schema, point: Vec3, normal: Vec3): number {
  let e = 0;
  for (const em of emitters) {
    if (em.kind === "rect") {
      const c = apply(pose, em.center);
      const n = rotate(pose.rotation, em.normal);
      const u = rotate(pose.rotation, em.u);
      const v = cross(n, u);
      const dA = (em.width * em.height) / (PATCHES * PATCHES);
      for (let i = 0; i < PATCHES; i++) {
        for (let j = 0; j < PATCHES; j++) {
          const a = ((i + 0.5) / PATCHES - 0.5) * em.width;
          const b = ((j + 0.5) / PATCHES - 0.5) * em.height;
          const q: Vec3 = [c[0] + a * u[0] + b * v[0], c[1] + a * u[1] + b * v[1], c[2] + a * u[2] + b * v[2]];
          const d = sub(point, q);
          const r2 = dot(d, d);
          if (!(r2 > 0)) continue;
          const r = Math.sqrt(r2);
          const cosE = dot(n, d) / r;
          const cosR = -dot(normal, d) / r;
          if (cosE > 0 && cosR > 0) e += (em.radiance * dA * cosE * cosR) / r2;
        }
      }
    } else {
      const c = apply(pose, em.center);
      const d = sub(point, c);
      const r2 = dot(d, d);
      if (!(r2 > 0)) continue;
      const r = Math.sqrt(r2);
      const cosR = -dot(normal, d) / r;
      if (cosR <= 0) continue;
      if (em.kind === "spot") {
        const axis = rotate(pose.rotation, em.axis);
        if (dot(axis, d) / r < Math.cos(em.halfAngle)) continue;
      }
      e += (em.intensity * cosR) / r2;
    }
  }
  return e;
}

/**
 * The radiance of a target's white at `targetPose` under `lights` (each with its world pose) and
 * a uniform ambient light of radiance `ambient` (W/(m²·sr); it irradiates a surface by π times
 * that, so the white gains `white · ambient`).
 */
export function whiteRadiance(
  lights: readonly { emitters: readonly Emitter[]; pose: Iso3Schema }[],
  targetPose: Iso3Schema,
  white: number,
  ambient = 0,
): number {
  const point = targetPose.translation;
  const normal = rotate(targetPose.rotation, [0, 0, 1]);
  let e = 0;
  for (const l of lights) e += irradianceAt(l.emitters, l.pose, point, normal);
  return (white * e) / Math.PI + white * ambient;
}

function median(values: number[]): number {
  const s = [...values].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m]! : 0.5 * (s[m - 1]! + s[m]!);
}

/** The samples the meter reads: every capture of `baked`, or its first sample when it has none. */
export function meteredSamples(baked: BakedScenario): number[] {
  const captured = baked.samples.flatMap((s, k) => (s.capture ? [k] : []));
  return captured.length > 0 ? captured : baked.samples.length > 0 ? [0] : [];
}

/**
 * The radiance of the brightest target's white, metered at every capture of `baked` (or its
 * first sample when it has none), as the median over them; `null` when no light reaches a
 * target, or the scene has no light (and no `ambient` radiance, W/(m²·sr), and no walls) or no
 * target. `walls` adds an enclosure's light: its irradiance on a target at a sample (W/m², the
 * kernel's radiosity, `cellLight.ts`). `albedo` meters a matte surface of that albedo lit as
 * each target is, in place of the targets' whites (the 3-D view's cap, `viewExposure.ts`).
 */
export function meterWhite(
  lights: readonly LightSpec[],
  targets: readonly TargetSpec[],
  baked: BakedScenario,
  ambient = 0,
  walls?: WallsAt,
  albedo?: number,
): number | null {
  const hasAmbient = ambient > 0 || walls !== undefined;
  if ((lights.length === 0 && !hasAmbient) || targets.length === 0 || baked.samples.length === 0) return null;
  const index = new Map(baked.frames.map((f, i) => [f, i]));
  const lit = lights.map((l) => ({ id: l.id, emitters: emittersOf(l) })).filter((l) => l.emitters.length > 0);
  if (lit.length === 0 && !hasAmbient) return null;
  const levels: number[] = [];
  for (const k of meteredSamples(baked)) {
    const s = baked.samples[k]!;
    const placed = lit.flatMap((l) => {
      const i = index.get(l.id);
      const pose = i === undefined ? undefined : s.world_se3_frame[i];
      return pose ? [{ emitters: l.emitters, pose }] : [];
    });
    let best = 0;
    for (const t of targets) {
      const i = index.get(t.id);
      const pose = i === undefined ? undefined : s.world_se3_frame[i];
      if (!pose) continue;
      const white = albedo ?? targetOptics(t.surface).white;
      const fromWalls = walls ? (white * walls(k, t.id)) / Math.PI : 0;
      best = Math.max(best, whiteRadiance(placed, pose, white, ambient) + fromWalls);
    }
    levels.push(best);
  }
  const m = median(levels);
  return m > 0 ? m : null;
}

/** The exposure that draws a white of radiance `white` at {@link WHITE_KEY}. */
export function exposureFor(white: number): number {
  return WHITE_KEY / white;
}
