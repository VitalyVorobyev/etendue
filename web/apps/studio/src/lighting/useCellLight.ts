/**
 * The enclosure's solve in the studio (`cellLight.ts`): solved after each commit settles (a
 * solve on G28.2's 1536 patches takes about half a second in wasm, too long for a slider tick:
 * see `docs/pivot/PLAN.md` P30), then read by the exposure meter.
 */

import { useEffect, useMemo } from "react";

import type { Baked } from "../kernel/etendue";
import {
  NO_CELL,
  SOLVE_DELAY_MS,
  type WallsAt,
  cellStore,
  enclosed,
  solveInto,
  solveSample,
  useCellState,
  wallsOnTargets,
} from "./cellLight";
import { meteredSamples } from "./exposure";

/** Solve the cell's enclosure once each commit has settled; without one, clear the store. */
export function useCellSolve(current: Baked): void {
  const { session, baked } = current;
  const has = enclosed(current.loaded.scene);
  useEffect(() => {
    if (!has) {
      cellStore.set({ ...NO_CELL, version: cellStore.get().version + 1 });
      return;
    }
    cellStore.set({ pending: true });
    const timer = setTimeout(() => solveInto(session, baked, solveSample(baked)), SOLVE_DELAY_MS);
    return () => clearTimeout(timer);
  }, [has, session, baked, current.loaded.scene]);
  useEffect(() => () => cellStore.set({ pending: false }), []);
}

/** What the meter takes of the walls. */
export interface MeterWalls {
  /** Their irradiance on each target at each metered sample; absent without a solved enclosure. */
  walls: WallsAt | undefined;
  /** A solve is due: the meter keeps what it showed until it lands. */
  stale: boolean;
  /** The median over the metered samples of the brightest target's walls irradiance, W/m². */
  level: number | null;
}

/** The walls' light for the exposure meter, from the kept solve. */
export function useMeterWalls(current: Baked): MeterWalls {
  const { session, baked } = current;
  const { scene } = current.loaded;
  const cell = useCellState();
  return useMemo(() => {
    if (!enclosed(scene)) return { walls: undefined, stale: false, level: null };
    const samples = meteredSamples(baked);
    const targets = (scene.targets ?? []).map((t) => t.id);
    const walls = wallsOnTargets(session, baked, samples, targets);
    if (!walls) {
      const due = cell.pending || (cell.solve === null && cell.error === null);
      return { walls: undefined, stale: due, level: null };
    }
    const best = samples.map((k) => Math.max(0, ...targets.map((t) => walls(k, t)))).sort((a, b) => a - b);
    const level = best.length > 0 ? best[best.length >> 1]! : null;
    return { walls, stale: false, level };
    // Any change of the cell's state (a solve landed: its version) re-reads the session's kept solve.
  }, [session, baked, scene, cell]);
}
