/**
 * Where the 3-D view's key light comes from, and what its shadow covers: a display aid that gives
 * the cell's things form and contact shadows (`ViewLook.tsx`). It stands where the cell's
 * dominant light is when that is above the cell (ceiling strips: the power-weighted centre of
 * the lights above the scene's middle), tilted at least {@link KEY_TILT} off the vertical so
 * vertical faces take some of it; otherwise (a light table below, a ring around the rig, no
 * light) from above the front, as a studio key. Never from below: a key from below would
 * cast its shadows onto nothing.
 */

import type { BakedScenario, LightSpec, SceneSpec } from "@etendue/wasm";

type V = [number, number, number];

/** The key's least tilt off the vertical, rad (about 40°). */
export const KEY_TILT = 0.7;
/** The key's largest tilt off the vertical, rad (about 54°). */
export const KEY_MAX_TILT = 0.95;
/**
 * The key's azimuth when the cell's light gives it none, rad: from −y, a little toward −x, about
 * 55° to the left of the opening view's eye (`scene/framing.ts`, from the front right), so what
 * faces the viewer is lit and the shadows fall away from it.
 */
export const KEY_AZIMUTH = (-5 * Math.PI) / 9;

/** How far a light must sit above the scene's middle to count as overhead, m. */
const OVERHEAD = 0.05;

/** The scene's extent the shadow covers: a centre and a radius, m. */
export interface Bounds {
  centre: V;
  radius: number;
}

/** The world position of every frame of `baked` at sample `k`, by id. */
function positionsAt(baked: BakedScenario, k: number): Map<string, V> {
  const out = new Map<string, V>();
  const sample = baked.samples[k];
  if (!sample) return out;
  baked.frames.forEach((f, i) => {
    const t = sample.world_se3_frame[i]?.translation;
    if (t) out.set(f, [t[0], t[1], t[2]]);
  });
  return out;
}

/**
 * What the key's shadow covers: the box of every frame over every sample of `baked`, an
 * enclosure's box included (its frame is its floor's centre), grown by `margin`; a sphere of
 * `margin` at the origin when there is nothing.
 */
export function sceneBounds(scene: SceneSpec, baked: BakedScenario, margin = 0.3): Bounds {
  const lo: V = [Infinity, Infinity, Infinity];
  const hi: V = [-Infinity, -Infinity, -Infinity];
  const add = (p: readonly number[]) => {
    for (let a = 0; a < 3; a++) {
      lo[a] = Math.min(lo[a]!, p[a]!);
      hi[a] = Math.max(hi[a]!, p[a]!);
    }
  };
  for (const s of baked.samples) for (const pose of s.world_se3_frame) if (pose) add(pose.translation);
  const first = positionsAt(baked, 0);
  for (const e of scene.enclosures ?? []) {
    const o = first.get(e.id);
    if (!o) continue;
    const [sx, sy, sz] = e.size_m;
    add([o[0] - sx / 2, o[1] - sy / 2, o[2]]);
    add([o[0] + sx / 2, o[1] + sy / 2, o[2] + sz]);
  }
  if (!Number.isFinite(lo[0])) return { centre: [0, 0, 0], radius: margin };
  const centre: V = [(lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2, (lo[2] + hi[2]) / 2];
  const half = Math.hypot(hi[0] - lo[0], hi[1] - lo[1], hi[2] - lo[2]) / 2;
  return { centre, radius: half + margin };
}

/** The unit direction at tilt `tilt` off +Z and azimuth `azimuth` (about +Z, from +X). */
function fromAngles(tilt: number, azimuth: number): V {
  const s = Math.sin(tilt);
  return [s * Math.cos(azimuth), s * Math.sin(azimuth), Math.cos(tilt)];
}

/**
 * The unit direction from `centre` toward the key light: toward the power-weighted centre of the
 * lights of `lights` (each at `positions`) that are above `centre`, its tilt off the vertical
 * clamped to [{@link KEY_TILT}, {@link KEY_MAX_TILT}] (an overhead centre keeps
 * {@link KEY_AZIMUTH}); from {@link KEY_AZIMUTH} at {@link KEY_TILT} when none is above.
 */
export function keyDirection(lights: readonly LightSpec[], positions: ReadonlyMap<string, V>, centre: V): V {
  const sum: V = [0, 0, 0];
  let weight = 0;
  for (const l of lights) {
    const p = positions.get(l.id);
    if (!p || !(l.power_w > 0) || p[2] < centre[2] + OVERHEAD) continue;
    for (let a = 0; a < 3; a++) sum[a]! += l.power_w * p[a]!;
    weight += l.power_w;
  }
  if (weight === 0) return fromAngles(KEY_TILT, KEY_AZIMUTH);
  const d: V = [sum[0] / weight - centre[0], sum[1] / weight - centre[1], sum[2] / weight - centre[2]];
  const horizontal = Math.hypot(d[0], d[1]);
  const tilt = Math.min(KEY_MAX_TILT, Math.max(KEY_TILT, Math.atan2(horizontal, d[2])));
  // An overhead centre (lights all round) has no azimuth of its own.
  const azimuth = horizontal > 0.25 * Math.abs(d[2]) ? Math.atan2(d[1], d[0]) : KEY_AZIMUTH;
  return fromAngles(tilt, azimuth);
}

/** The key light of `scene` as `baked` places it (its first sample): its direction and what its shadow covers. */
export function keyLight(scene: SceneSpec, baked: BakedScenario): { direction: V; bounds: Bounds } {
  const bounds = sceneBounds(scene, baked);
  return { direction: keyDirection(scene.lights ?? [], positionsAt(baked, 0), bounds.centre), bounds };
}
