/**
 * The laser frame's exposure: the radiance of the brightest laser stripe on a target, metered
 * over the program's captures as the target frame's white is (`exposure.ts`), so the stripe is
 * drawn as a bright line — a laser camera exposes for its line. The scene states no exposure of
 * its own for a laser frame, so this is the studio's choice, and the UI says so.
 */

import type { BakedScenario, CameraSpec, LaserSpec, SceneSpec } from "@etendue/wasm";

import {
  DEFAULT_LASER_POWER_W,
  type PlanarTarget,
  frameOfPose,
  stripeOnTarget,
  stripeRadiance,
  stripeWidth,
  sub,
} from "../scene/laserGeometry";

/** The linear level (before tone mapping) a metered stripe is drawn at: near the top. */
export const STRIPE_KEY = 1.0;

/** A laser snap's exposure, s: a real station's laser images integrate about 90 µs. */
export const LASER_EXPOSURE_S = 90e-6;

/**
 * The target frame's exposure, s. The studio loads no photometric document with a scene (the
 * CLI's render takes one), so this is the default a station's target frame is taken at.
 */
export const TARGET_EXPOSURE_S = 0.02;

/**
 * How bright the station shows in a laser frame, relative to the target frame: the ratio of the
 * two exposures (90 µs / 20 ms ≈ 1/220), so a camera's laser image is its stripe on black, as a
 * real laser snap is.
 */
export const LASER_FRAME_STATION = LASER_EXPOSURE_S / TARGET_EXPOSURE_S;

function pixelAngleOf(camera: CameraSpec): number | null {
  const fx = camera.params.intrinsics.fx;
  return typeof fx === "number" && fx > 0 ? 1 / fx : null;
}

/**
 * The angle a pixel subtends for `laser`'s stripe: of the camera it is linked to, else the finest
 * of the scene's cameras, else a milliradian.
 */
export function laserPixelAngle(scene: SceneSpec, laser: LaserSpec): number {
  const cameras = scene.cameras ?? [];
  const own = cameras.find((c) => c.id === laser.camera);
  const angle = own ? pixelAngleOf(own) : null;
  if (angle !== null) return angle;
  const all = cameras.flatMap((c) => {
    const a = pixelAngleOf(c);
    return a === null ? [] : [a];
  });
  return all.length > 0 ? Math.min(...all) : 1e-3;
}

/** A planar target a stripe is metered on: its frame's name, half extents and white reflectance. */
export interface MeteredTarget {
  id: string;
  half: readonly [number, number];
  white: number;
}

function median(values: number[]): number {
  const s = [...values].sort((a, b) => a - b);
  const m = s.length >> 1;
  return s.length % 2 ? s[m]! : 0.5 * (s[m - 1]! + s[m]!);
}

/**
 * The radiance of the brightest stripe on a target at every capture of `baked` (its first
 * sample without captures), as the median over the captures where a stripe lands; `null` when
 * none does.
 */
export function meterStripe(scene: SceneSpec, targets: readonly MeteredTarget[], baked: BakedScenario): number | null {
  const lasers = scene.lasers ?? [];
  if (lasers.length === 0 || targets.length === 0 || baked.samples.length === 0) return null;
  const index = new Map(baked.frames.map((f, i) => [f, i]));
  const captured = baked.samples.filter((s) => s.capture);
  const samples = captured.length > 0 ? captured : [baked.samples[0]!];
  const angles = lasers.map((l) => laserPixelAngle(scene, l));
  const levels: number[] = [];
  for (const s of samples) {
    const pose = (id: string) => {
      const i = index.get(id);
      return i === undefined ? undefined : s.world_se3_frame[i];
    };
    let best = 0;
    lasers.forEach((l, li) => {
      const lp = pose(l.id);
      if (!lp) return;
      const laser = { frame: frameOfPose(lp), halfAngle: l.fan_half_angle, length: l.fan_length };
      for (const t of targets) {
        const tp = pose(t.id);
        if (!tp) continue;
        const target: PlanarTarget = { frame: frameOfPose(tp), halfWidth: t.half[0], halfHeight: t.half[1] };
        const seg = stripeOnTarget(laser, target);
        if (!seg) continue;
        const length = Math.hypot(...sub(seg[1], seg[0]));
        const mid: [number, number, number] = [
          (seg[0][0] + seg[1][0]) / 2,
          (seg[0][1] + seg[1][1]) / 2,
          (seg[0][2] + seg[1][2]) / 2,
        ];
        const width = stripeWidth(2 * l.beam_waist_m, angles[li]!, Math.hypot(...sub(mid, laser.frame.origin)));
        best = Math.max(best, stripeRadiance(t.white, l.power_w ?? DEFAULT_LASER_POWER_W, length, width));
      }
    });
    if (best > 0) levels.push(best);
  }
  return levels.length > 0 ? median(levels) : null;
}
