/**
 * The 3-D view's opening framing: the measurement volume — where the rigs, cameras, lasers and
 * targets are at the program's captures (the robot's wrist region for a rig on the flange) —
 * seen whole at the view's field of view, from the front right and above unless that looks into
 * a light's face (a ring around the rig, a table): then from the nearest direction that sees the
 * light edge-on, so the rig, the target and the gap between them show. Not the station's light,
 * nor the workcell around it.
 */

import type { BakedScenario, SceneSpec } from "@etendue/wasm";

import { frameOfPose } from "./laserGeometry";

/** Elevations tried, rad, and azimuth steps from the front right (−45°), in order of preference. */
const ELEVATIONS = [0.5, 0.25, 0.9];
const AZIMUTHS = [0, 1, -1, 2, -2, 3, -3, 4].map((k) => -Math.PI / 4 + (k * Math.PI) / 4);

/** A face the view should not look into: a light's frame (its face is its local `xy` plane). */
export type Obstacle = string;

/** The lights of `scene`, whose faces the opening view avoids. */
export function lightObstacles(scene: SceneSpec): Obstacle[] {
  return (scene.lights ?? []).map((l) => l.id);
}

type V = [number, number, number];

/** How much a view along `dir` looks into the faces `normals`: the largest |cos| between them. */
function faceOn(dir: V, normals: readonly V[]): number {
  let worst = 0;
  for (const n of normals) worst = Math.max(worst, Math.abs(dir[0] * n[0] + dir[1] * n[1] + dir[2] * n[2]));
  return worst;
}

/** The smallest radius framed, m. */
const MIN_RADIUS = 0.15;

export interface Framing {
  eye: [number, number, number];
  target: [number, number, number];
}

/** The frames the view opens on: every rig, camera, laser and target of `scene`. */
export function measuredFrames(scene: SceneSpec): string[] {
  return [...(scene.rigs ?? []), ...(scene.cameras ?? []), ...(scene.lasers ?? []), ...(scene.targets ?? [])].map(
    (e) => e.id,
  );
}

/**
 * The framing of `frames` over the captures of `baked` (every sample when it has none), with a
 * vertical field of view of `fovDeg`; `null` when none of them has a pose.
 */
export function frameVolume(
  baked: BakedScenario,
  frames: readonly string[],
  obstacles: readonly Obstacle[] = [],
  fovDeg = 45,
): Framing | null {
  const index = new Map(baked.frames.map((f, i) => [f, i]));
  const ids = frames.flatMap((f) => {
    const i = index.get(f);
    return i === undefined ? [] : [i];
  });
  const captured = baked.samples.filter((s) => s.capture);
  const samples = captured.length > 0 ? captured : baked.samples;
  const lo = [Infinity, Infinity, Infinity];
  const hi = [-Infinity, -Infinity, -Infinity];
  for (const s of samples) {
    for (const i of ids) {
      const t = s.world_se3_frame[i]?.translation;
      if (!t) continue;
      for (let a = 0; a < 3; a++) {
        lo[a] = Math.min(lo[a]!, t[a]!);
        hi[a] = Math.max(hi[a]!, t[a]!);
      }
    }
  }
  if (!Number.isFinite(lo[0])) return null;
  const target: [number, number, number] = [0, 1, 2].map((a) => (lo[a]! + hi[a]!) / 2) as [number, number, number];
  const radius = Math.max(MIN_RADIUS, Math.hypot(hi[0]! - lo[0]!, hi[1]! - lo[1]!, hi[2]! - lo[2]!) / 2);
  // Far enough that a sphere of the radius fills the field of view, with a margin.
  const distance = (1.35 * radius) / Math.sin(((fovDeg / 2) * Math.PI) / 180);
  // Each light's face normal at the captures.
  const normals = obstacles.flatMap((o) => {
    const i = index.get(o);
    if (i === undefined) return [];
    return samples.flatMap((sample) => {
      const pose = sample.world_se3_frame[i];
      return pose ? [frameOfPose(pose).z as V] : [];
    });
  });
  const candidates = ELEVATIONS.flatMap((el) =>
    AZIMUTHS.map((az): V => [Math.cos(el) * Math.cos(az), Math.cos(el) * Math.sin(az), Math.sin(el)]),
  );
  const scores = candidates.map((d) => faceOn(d, normals));
  const least = Math.min(...scores);
  // The preferred direction among those nearly as edge-on as the best (the default when no light).
  const dir = candidates[scores.findIndex((v) => v <= least + 0.15)]!;
  const eye: V = [0, 1, 2].map((a) => target[a]! + distance * dir[a]!) as V;
  return { eye, target };
}
