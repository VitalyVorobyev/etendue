/**
 * The laser hexagon at a pose: the lines a rig's laser planes cut in the plane across the rig's
 * axis at the target's height, seen along the axis (in the rig frame's `xy`), and the polygon
 * they close. A ring of lasers aimed inward closes a regular polygon about the axis. Its numbers
 * — inradius, side spread, centre offset, each stripe's angle in its camera — are the kernel's
 * (`etendue-core::assembly`, G27.1), measured on the same plane; the drawing is the same lines.
 */

import type { Assembly, CameraSpec, Iso3Schema, LaserSpec, SceneSpec } from "@etendue/wasm";

import { type Laser, type Line2, type Vec3, dot, frameOfPose, planeLine, sub, toFrameXY } from "../scene/laserGeometry";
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
}

/** The kernel's measurement on the plane (`etendue-core::assembly`), `null` where it refused. */
export interface HexagonNumbers {
  /** Mean distance of the lines from the axis, m (negative once the planes have crossed it). */
  inradius_m: number;
  /** The polygon's sides, `(longest − shortest) / mean` (G27.1). */
  side_spread: number;
  centre_offset_m: number;
  /** The largest angle of a visible stripe from its camera's image rows, rad, and how many are visible. */
  worst_angle_rad: number | null;
  visible: number;
  pairs: number;
}

export interface Hexagon {
  rig: string;
  target: string;
  /** The plane's height along the rig's +Z, m: the target's centre there. */
  height_m: number;
  lines: HexagonLine[];
  /** The polygon the lines enclose about the axis, or why they enclose none (for the drawing). */
  polygon: InnerPolygon;
  numbers: HexagonNumbers | null;
}

/** The kernel's assembly check of units in a rig frame named `rig` (`rigAssembly`). */
export type AssemblyCheck = (cameras: CameraSpec[], lasers: LaserSpec[], heights: number[]) => Assembly;

/**
 * The rig's cameras and lasers in a rig frame named `rig`, as the kernel's check takes them: the
 * cameras on the rig, the lasers on it or on one of its cameras; `null` when a laser hangs
 * elsewhere (the check would not see it).
 */
export function rigUnits(scene: SceneSpec, rig: string): { cameras: CameraSpec[]; lasers: LaserSpec[] } | null {
  const cameras = (scene.cameras ?? []).filter((c) => c.parent === rig).map((c) => ({ ...c, parent: "rig" }));
  const ids = new Set(cameras.map((c) => c.id));
  const all = (scene.lasers ?? []).filter((l) => l.parent === rig || ids.has(l.parent));
  const lasers = all.map((l) => (l.parent === rig ? { ...l, parent: "rig" } : l));
  return cameras.length > 0 && lasers.length > 0 ? { cameras, lasers } : null;
}

/** The kernel's numbers at `height` from `check`, or `null`. */
function numbersAt(
  check: AssemblyCheck,
  units: { cameras: CameraSpec[]; lasers: LaserSpec[] },
  height: number,
): HexagonNumbers | null {
  let a: Assembly;
  try {
    a = check(units.cameras, units.lasers, [height]);
  } catch {
    return null;
  }
  const poly = a.polygons[0];
  if (!poly) return null;
  const visible = a.pairs.flatMap((p) => p.stripes.filter((s) => s.visible));
  return {
    inradius_m: poly.inradius_m,
    side_spread: poly.side_spread,
    centre_offset_m: poly.centre_offset_m,
    worst_angle_rad: visible.length > 0 ? Math.max(...visible.map((s) => Math.abs(s.angle_rad))) : null,
    visible: visible.length,
    pairs: a.pairs.length,
  };
}

/**
 * The hexagon of `scene` with every frame at `pose(id)`, at the height of its first planar
 * target with an extent (`extent(id)`); its numbers from `check` (the kernel), when given;
 * `null` without a laser rig, a target or a pose.
 */
export function hexagonAt(
  scene: SceneSpec,
  pose: (id: string) => Iso3Schema | null | undefined,
  extent: (id: string) => readonly [number, number] | null | undefined,
  check?: AssemblyCheck,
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
  if (!targetPose) return null;
  const height = dot(sub(targetPose.translation, rigFrame.origin), rigFrame.z);
  const on: Vec3 = [
    rigFrame.origin[0] + height * rigFrame.z[0],
    rigFrame.origin[1] + height * rigFrame.z[1],
    rigFrame.origin[2] + height * rigFrame.z[2],
  ];
  const lines: HexagonLine[] = [];
  const cameras = (scene.cameras ?? []).map((c) => c.id);
  for (const [index, l] of (scene.lasers ?? []).entries()) {
    const p = pose(l.id);
    if (!p) continue;
    const laser: Laser = { frame: frameOfPose(p), halfAngle: l.fan_half_angle, length: l.fan_length };
    const cut = planeLine(laser, on, rigFrame.z);
    if (!cut) continue;
    const camera = l.camera ? cameras.indexOf(l.camera) : -1;
    lines.push({
      laser: l.id,
      label: String(camera >= 0 ? camera : index),
      wavelength: l.wavelength_nm,
      line: toFrameXY(rigFrame, cut.point, cut.dir),
    });
  }
  if (lines.length === 0) return null;
  const units = check ? rigUnits(scene, rig) : null;
  return {
    rig,
    target: target.id,
    height_m: height,
    lines,
    polygon: innerPolygon(lines.map((l) => l.line)),
    numbers: check && units ? numbersAt(check, units, height) : null,
  };
}
