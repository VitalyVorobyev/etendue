/**
 * The laser hexagon at a pose: the lines where a rig's laser planes cut the target's plane, seen
 * along the rig's axis (in the rig frame's `xy`), with the stripe each draws on the target. A
 * ring of lasers aimed inward cuts a regular polygon about the axis; how far each line is from
 * the axis, and how much those distances differ, is the check.
 */

import type { Iso3Schema, SceneSpec } from "@etendue/wasm";

import {
  type Laser,
  type Line2,
  type PlanarTarget,
  frameOfPose,
  hexagonMetrics,
  planeLine,
  stripeOnTarget,
  toFrameXY,
} from "../scene/laserGeometry";
import { type InnerPolygon, innerPolygon } from "./innerPolygon";

/** Every entity's parent, by id. */
function parents(scene: SceneSpec): Map<string, string> {
  const out = new Map<string, string>();
  for (const list of [
    scene.frames,
    scene.rigs,
    scene.cameras,
    scene.lasers,
    scene.lights,
    scene.targets,
    scene.parts,
  ]) {
    for (const e of (list ?? []) as { id: string; parent: string }[]) out.set(e.id, e.parent);
  }
  return out;
}

/** The rig most of the scene's lasers hang from (through any chain of frames), if any. */
export function laserRig(scene: SceneSpec): string | null {
  const rigs = new Set((scene.rigs ?? []).map((r) => r.id));
  const up = parents(scene);
  const counts = new Map<string, number>();
  for (const l of scene.lasers ?? []) {
    let at: string | undefined = l.parent;
    for (let hops = 0; at !== undefined && hops < 64; hops++) {
      if (rigs.has(at)) {
        counts.set(at, (counts.get(at) ?? 0) + 1);
        break;
      }
      at = up.get(at);
    }
  }
  let best: string | null = null;
  for (const [rig, n] of counts) if (best === null || n > counts.get(best)!) best = rig;
  return best;
}

export interface HexagonLine {
  laser: string;
  /** What its side is labelled: its camera's index among the scene's cameras, else its own. */
  label: string;
  wavelength: number;
  line: Line2;
  /** The stripe on the target, in the same `xy`, if the sheet reaches it. */
  stripe: [[number, number], [number, number]] | null;
}

export interface Hexagon {
  rig: string;
  target: string;
  lines: HexagonLine[];
  /** Each line's distance from the axis, their mean and relative spread (max − min) / mean. */
  metrics: ReturnType<typeof hexagonMetrics>;
  /** The polygon the lines enclose about the axis, or why they enclose none. */
  polygon: InnerPolygon;
}

/**
 * The hexagon of `scene` with every frame at `pose(id)`, on its first planar target (extent from
 * `extent(id)`); `null` without a laser rig, a target or a pose.
 */
export function hexagonAt(
  scene: SceneSpec,
  pose: (id: string) => Iso3Schema | null | undefined,
  extent: (id: string) => readonly [number, number] | null | undefined,
): Hexagon | null {
  const rig = laserRig(scene);
  if (!rig) return null;
  const rigPose = pose(rig);
  if (!rigPose) return null;
  const rigFrame = frameOfPose(rigPose);
  const target = (scene.targets ?? []).find(
    (t) => !(t.geometry.type === "printed" && t.geometry.target.kind === "puzzlepole") && extent(t.id),
  );
  if (!target) return null;
  const targetPose = pose(target.id);
  const size = extent(target.id);
  if (!targetPose || !size) return null;
  const planar: PlanarTarget = { frame: frameOfPose(targetPose), halfWidth: size[0] / 2, halfHeight: size[1] / 2 };
  const lines: HexagonLine[] = [];
  const cameras = (scene.cameras ?? []).map((c) => c.id);
  for (const [index, l] of (scene.lasers ?? []).entries()) {
    const p = pose(l.id);
    if (!p) continue;
    const laser: Laser = { frame: frameOfPose(p), halfAngle: l.fan_half_angle, length: l.fan_length };
    const cut = planeLine(laser, planar.frame.origin, planar.frame.z);
    if (!cut) continue;
    const seg = stripeOnTarget(laser, planar);
    const xy = (q: readonly [number, number, number]): [number, number] => {
      const { point } = toFrameXY(rigFrame, q, [1, 0, 0]);
      return point;
    };
    const camera = l.camera ? cameras.indexOf(l.camera) : -1;
    lines.push({
      laser: l.id,
      label: String(camera >= 0 ? camera : index),
      wavelength: l.wavelength_nm,
      line: toFrameXY(rigFrame, cut.point, cut.dir),
      stripe: seg ? [xy(seg[0]), xy(seg[1])] : null,
    });
  }
  if (lines.length === 0) return null;
  const cut = lines.map((l) => l.line);
  return { rig, target: target.id, lines, metrics: hexagonMetrics(cut), polygon: innerPolygon(cut) };
}
