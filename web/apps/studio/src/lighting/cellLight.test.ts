import type {
  BakedScenario,
  CellPatches,
  CellSolve,
  EtendueScene,
  Frames,
  Iso3Schema,
  TargetSpec,
} from "@etendue/wasm";
import { beforeEach, describe, expect, it } from "vitest";

import { NO_CELL, cellStore, framesAt, framesFrom, solveInto, solveSample, wallsOnTargets } from "./cellLight";
import { meterWhite, meteredSamples } from "./exposure";

const IDENTITY: Iso3Schema = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };
const at = (z: number): Iso3Schema => ({ rotation: [0, 0, 0, 1], translation: [0, 0, z] });

const BAKED: BakedScenario = {
  version: 1,
  dt: 0.01,
  frames: ["world", "card"],
  robots: [],
  samples: [
    { t: 0, joint_positions: [], world_se3_frame: [IDENTITY, at(0.1)] },
    { t: 1, joint_positions: [], world_se3_frame: [IDENTITY, at(0.2)], capture: { id: "a" } },
    { t: 2, joint_positions: [], world_se3_frame: [IDENTITY, at(0.3)], capture: { id: "b" } },
  ],
};

const CARD: TargetSpec = {
  id: "card",
  parent: "world",
  parent_se3_self: IDENTITY,
  geometry: { type: "rectangle", width: 0.2, height: 0.15 },
  surface: { white_reflectance: 0.8, black_reflectance: 0.05 },
};

const SOLVE: CellSolve = {
  enclosure: "cell",
  strips: ["s"],
  left_out: [],
  divisions: [16, 16, 16],
  patches: 1536,
  iterations: 212,
  error_bound: 1e-10,
  mean_radiance: 3,
  cached: false,
};

const PATCHES: CellPatches = { enclosure: "cell", size_m: [1, 1, 1], faces: [] };

/** A session whose walls put `10 · z` W/m² on a point at height z, solved or not. */
function fakeSession(solved: { value: boolean }, calls: string[] = []): EtendueScene {
  return {
    solveCell: (frames: Frames) => {
      calls.push(`solve ${Object.keys(frames).join(",")}`);
      return { ...SOLVE, cached: calls.length > 1 };
    },
    cellPatches: () => {
      calls.push("patches");
      return PATCHES;
    },
    cellIrradiance: (_frames: Frames, points: readonly number[]) => {
      if (!solved.value) return undefined;
      const out = new Float64Array((points.length / 6) * 2);
      for (let i = 0; i < points.length / 6; i++) out[2 * i + 1] = 10 * points[6 * i + 2]!;
      return out;
    },
  } as unknown as EtendueScene;
}

describe("the cell's light", () => {
  beforeEach(() => cellStore.set(NO_CELL));

  it("reads every frame at a sample, and solves at the first capture", () => {
    expect(framesAt(BAKED, 1)).toEqual({ world: IDENTITY, card: at(0.2) });
    expect(framesAt(BAKED, 9)).toEqual({});
    expect(framesFrom(["card", "gone"], (name, k) => (name === "card" ? at(k) : undefined), 4)).toEqual({
      card: at(4),
    });
    expect(solveSample(BAKED)).toBe(1);
    expect(solveSample({ ...BAKED, samples: [BAKED.samples[0]!] })).toBe(0);
    expect(meteredSamples(BAKED)).toEqual([1, 2]);
  });

  it("keeps the patches of a solve it did not repeat", () => {
    const calls: string[] = [];
    const session = fakeSession({ value: true }, calls);
    solveInto(session, BAKED, 1);
    expect(cellStore.get()).toMatchObject({ version: 1, solve: { cached: false }, patches: PATCHES, pending: false });
    expect(cellStore.get().ms).not.toBeNull();
    solveInto(session, BAKED, 1);
    expect(cellStore.get()).toMatchObject({ version: 2, solve: { cached: true }, patches: PATCHES });
    expect(calls).toEqual(["solve world,card", "patches", "solve world,card"]);
  });

  it("says why a solve failed", () => {
    const session = {
      solveCell: () => {
        throw new Error("no pose");
      },
    } as unknown as EtendueScene;
    solveInto(session, BAKED, 1);
    expect(cellStore.get()).toMatchObject({ solve: null, error: "no pose" });
  });

  it("meters the walls' light on the target, or nothing while it is not solved", () => {
    const solved = { value: false };
    const session = fakeSession(solved);
    expect(wallsOnTargets(session, BAKED, [1, 2], ["card"])).toBeNull();
    solved.value = true;
    const walls = wallsOnTargets(session, BAKED, [1, 2], ["card"])!;
    expect(walls(1, "card")).toBeCloseTo(2, 12);
    expect(walls(2, "card")).toBeCloseTo(3, 12);
    expect(walls(0, "card")).toBe(0);
    // Lit by the walls alone (no light reaches it directly): the median white, ρE/π (the median
    // of two captures is their mean).
    expect(meterWhite([], [CARD], BAKED)).toBeNull();
    const white = meterWhite([], [CARD], BAKED, 0, walls)!;
    expect(white).toBeCloseTo((0.8 * 2.5) / Math.PI, 12);
  });
});
