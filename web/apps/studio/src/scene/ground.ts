/**
 * The 3-D view's ground for a scene (`scene/plinth.ts`): what stands at the cell's mounting plane
 * and how low its parts reach, read from the scene's frames at the first sample and the parts'
 * mesh boxes.
 */

import type { BakedScenario, SceneSpec } from "@etendue/wasm";

import { framesAt } from "../lighting/cellLight";
import { type PartBox, partCorners } from "./partBounds";
import type { GroundInput } from "./plinth";

type V = [number, number, number];

/** A rig's opening: past its farthest camera or laser, plus room for the housings. */
const RIG_ROOM = 0.035;

export function groundInput(scene: SceneSpec, baked: BakedScenario, parts: ReadonlyMap<string, PartBox>): GroundInput {
  const frames = framesAt(baked, 0);
  const at = (id: string): V | null => {
    const t = frames[id]?.translation;
    return t ? [t[0], t[1], t[2]] : null;
  };
  const bases = (scene.robots ?? []).flatMap((r) => {
    const p = at(r.id) ?? (r.parent === "world" ? r.parent_se3_self.translation : null);
    return p ? [p] : [];
  });
  const enclosures = (scene.enclosures ?? []).flatMap((e) => {
    const o = at(e.id);
    if (!o) return [];
    const [sx, sy] = e.size_m;
    return [
      {
        z: o[2],
        min: [o[0] - sx / 2, o[1] - sy / 2] as [number, number],
        max: [o[0] + sx / 2, o[1] + sy / 2] as [number, number],
      },
    ];
  });
  const devices = [...(scene.cameras ?? []), ...(scene.lasers ?? [])];
  // Rigs fixed in the cell (not carried by a robot): their openings.
  const carried = new Set((scene.robots ?? []).map((r) => r.id));
  const rigs = (scene.rigs ?? []).flatMap((rig) => {
    const o = at(rig.id);
    if (!o || [...carried].some((r) => rig.parent.startsWith(`${r}/`) || rig.parent === r)) return [];
    let reach = 0;
    for (const d of devices) {
      if (d.parent !== rig.id) continue;
      const p = at(d.id);
      if (p) reach = Math.max(reach, Math.hypot(p[0] - o[0], p[1] - o[1]));
    }
    return [{ at: o, radius: reach + RIG_ROOM }];
  });
  const lights = (scene.lights ?? []).flatMap((l) => {
    const o = at(l.id);
    if (!o) return [];
    const s = l.shape;
    const radius =
      s.type === "annulus" || s.type === "indirect_annular"
        ? s.outer_radius_m
        : s.type === "area"
          ? Math.hypot(s.size_m[0], s.size_m[1]) / 2
          : 0;
    return [{ at: o, radius }];
  });
  return { bases, enclosures, rigs, lights, parts: partCorners(parts, frames) };
}
