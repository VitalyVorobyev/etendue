/**
 * The enclosure's light (P30): the radiosity of a white cell's walls, solved in the kernel
 * (`solveCell`) once per set-up of the box and its strips and kept on the session, then read
 * per pose: the walls' irradiance on a target (the exposure meter), the light field of each
 * camera on each target, the walls' radiance per patch (the 3-D view).
 *
 * What it leaves out, wherever it is shown: nothing in the cell shades the walls or takes their
 * light (the robot, the rig, the targets: the solve is the empty cell's, an upper bound), the
 * walls are matte, and only `area` lights are bounced.
 */

import type { BakedScenario, CellPatches, CellSolve, EtendueScene, Frames, SceneSpec } from "@etendue/wasm";
import type { Iso3 } from "@vitavision/three";

import { createStore, useStore } from "../state/externalStore";

/** What the walls' light leaves out, wherever it is shown. */
export const WALLS_NOTE =
  "walls counted as an empty cell: the robot, the rig and the targets neither shade them nor take their light; matte walls; only area lights bounce";

/** Patches along each axis of the solve: G28.2's reference (the kernel's default). */
export const CELL_DIVISIONS = 16;

/** How long the cell waits after a commit before it is solved, ms: a burst of edits settles first. */
export const SOLVE_DELAY_MS = 250;

/** Every frame's world pose at sample `k` of `baked`. */
export function framesAt(baked: BakedScenario, k: number): Frames {
  const sample = baked.samples[k];
  if (!sample) return {};
  const out: Frames = {};
  baked.frames.forEach((f, i) => {
    const pose = sample.world_se3_frame[i];
    if (pose) out[f] = pose;
  });
  return out;
}

/** Every frame of `names` at sample `k` as `pose` reads it (an edit in progress included). */
export function framesFrom(
  names: readonly string[],
  pose: (name: string, k: number) => Iso3 | undefined,
  k: number,
): Frames {
  const out: Frames = {};
  for (const name of names) {
    const p = pose(name, k);
    if (p) out[name] = p;
  }
  return out;
}

/** The sample the cell is solved at: the first capture, else the first sample. */
export function solveSample(baked: BakedScenario): number {
  const k = baked.samples.findIndex((s) => s.capture);
  return k < 0 ? 0 : k;
}

/** Whether `scene` has an enclosure to solve. */
export const enclosed = (scene: SceneSpec): boolean => (scene.enclosures ?? []).length > 0;

export interface CellState {
  /** Bumped at every solve (kept or new), for what reads the walls to recompute. */
  version: number;
  /** The last solve's summary; `null` without an enclosure or before the first. */
  solve: CellSolve | null;
  /** Its walls per patch, for drawing. */
  patches: CellPatches | null;
  /** A commit is waiting for its solve: readers keep what they showed until it lands. */
  pending: boolean;
  /** How long the last solve that computed took, ms. */
  ms: number | null;
  /** Why the last solve failed. */
  error: string | null;
}

export const NO_CELL: CellState = { version: 0, solve: null, patches: null, pending: false, ms: null, error: null };

export const cellStore = createStore<CellState>(NO_CELL);

/** The cell's state, re-rendering on change. */
export function useCellState(): CellState {
  return useStore(cellStore);
}

/**
 * Solve `session`'s enclosure at sample `k` of `baked`; the store gets the summary, the patches
 * and the time. A set-up equal to the kept one is not solved again (`cached`).
 */
export function solveInto(session: EtendueScene, baked: BakedScenario, k: number): void {
  const prev = cellStore.get();
  try {
    const t0 = performance.now();
    const solve = session.solveCell(framesAt(baked, k), CELL_DIVISIONS);
    const ms = performance.now() - t0;
    cellStore.set({
      version: prev.version + 1,
      solve,
      patches: solve === null ? null : solve.cached && prev.patches ? prev.patches : session.cellPatches(),
      pending: false,
      ms: solve && !solve.cached ? ms : prev.ms,
      error: null,
    });
  } catch (e) {
    cellStore.set({
      version: prev.version + 1,
      solve: null,
      patches: null,
      pending: false,
      error: e instanceof Error ? e.message : String(e),
    });
  }
}

/** The walls' irradiance (W/m²) on a target at a sample: `(sample, target) → E`. */
export type WallsAt = (sample: number, target: string) => number;

/**
 * The walls' irradiance on each target (at its origin, facing its +Z) at each of `samples`, from
 * the kept solve; `null` when it is not the scene's at one of them (a solve is due).
 */
export function wallsOnTargets(
  session: EtendueScene,
  baked: BakedScenario,
  samples: readonly number[],
  targets: readonly string[],
): WallsAt | null {
  const out = new Map<number, Map<string, number>>();
  for (const k of samples) {
    const frames = framesAt(baked, k);
    const placed = targets.flatMap((t) => (frames[t] ? [[t, frames[t]] as const] : []));
    const points = placed.flatMap(([, p]) => [...p.translation, ...rotateZ(p.rotation)]);
    const e = session.cellIrradiance(frames, points);
    if (e === undefined) return null;
    out.set(k, new Map(placed.map(([t], i) => [t, e[2 * i + 1]!])));
  }
  return (k, t) => out.get(k)?.get(t) ?? 0;
}

/** The unit +Z of a frame turned by `q` (`[x, y, z, w]`). */
function rotateZ([x, y, z, w]: readonly number[]): [number, number, number] {
  return [2 * (x! * z! + w! * y!), 2 * (y! * z! - w! * x!), 1 - 2 * (x! * x! + y! * y!)];
}
