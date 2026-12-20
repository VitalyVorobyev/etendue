/**
 * The enclosure's solve in the studio (`cellLight.ts`): solved after each commit settles (a
 * solve on G28.2's 1536 patches takes about half a second in wasm, too long for a slider tick:
 * see `docs/pivot/PLAN.md` P30), then read by the exposure meter and the walls' light probe.
 */

import type { BakedScenario, EnclosureSpec, Iso3Schema, SceneSpec } from "@etendue/wasm";
import { useEffect, useMemo } from "react";
import type { SphericalHarmonics3 } from "three";

import type { Baked } from "../kernel/etendue";
import {
  NO_CELL,
  SOLVE_DELAY_MS,
  type WallsAt,
  cellStore,
  enclosed,
  framesAt,
  solveInto,
  solveSample,
  useCellState,
  wallsOnTargets,
} from "./cellLight";
import { meteredSamples } from "./exposure";
import { wallsProbe } from "./wallsProbe";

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

/**
 * Where the walls' light probe sits (world): the mean of the targets' origins over the metered
 * samples, so the light the probe gives the targets is the light the kernel's solve gives them
 * (and the meter counts); the enclosure's centre when the cell has no target.
 */
export function probePoint(
  scene: SceneSpec,
  baked: BakedScenario,
  enclosure: EnclosureSpec,
  pose: Iso3Schema,
): [number, number, number] {
  const sum = [0, 0, 0];
  let n = 0;
  for (const k of meteredSamples(baked)) {
    const frames = framesAt(baked, k);
    for (const t of scene.targets ?? []) {
      const p = frames[t.id]?.translation;
      if (!p) continue;
      sum.forEach((_, i) => (sum[i]! += p[i]!));
      n++;
    }
  }
  if (n > 0) return [sum[0]! / n, sum[1]! / n, sum[2]! / n];
  // The enclosure's centre: its frame's origin is the floor's centre, +Z up.
  const [x, y, z, w] = pose.rotation;
  const h = enclosure.size_m[2] / 2;
  const t = pose.translation;
  return [t[0] + 2 * (x * z + w * y) * h, t[1] + 2 * (y * z - w * x) * h, t[2] + (1 - 2 * (x * x + y * y)) * h];
}

/** The solved walls as a light probe (`wallsProbe.ts`), or `null` before the solve or without an enclosure. */
export function useWallsProbe(current: Baked): SphericalHarmonics3 | null {
  const { baked } = current;
  const { scene } = current.loaded;
  const { patches } = useCellState();
  return useMemo(() => {
    const enclosure = patches && (scene.enclosures ?? []).find((e) => e.id === patches.enclosure);
    if (!patches || !enclosure) return null;
    const pose = framesAt(baked, solveSample(baked))[enclosure.id];
    if (!pose) return null;
    return wallsProbe(enclosure, patches, pose, probePoint(scene, baked, enclosure, pose));
  }, [patches, scene, baked]);
}
