import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import {
  type CellPatches,
  type EnclosureSpec,
  EtendueScene,
  type Iso3Schema,
  type SceneSpec,
  initSync,
} from "@etendue/wasm";
import { beforeAll, describe, expect, it } from "vitest";

import { framesAt } from "./cellLight";
import { shIrradiance, wallRadianceAlong, wallsProbe } from "./wallsProbe";

const ROOT = resolve(process.cwd(), "../../..");

beforeAll(() => {
  initSync({ module: readFileSync(resolve(ROOT, "crates/etendue-wasm/pkg/etendue_wasm_bg.wasm")) });
});

const BOX: EnclosureSpec = {
  id: "cell",
  parent: "world",
  parent_se3_self: pose([0, 0, 0]),
  size_m: [1, 1, 1],
  reflectance: 0.9,
};

function pose(t: [number, number, number], q: [number, number, number, number] = [0, 0, 0, 1]): Iso3Schema {
  return { rotation: q, translation: t };
}

/** Patches of `BOX` at `radiance(face)`, `n` along each axis. */
function patches(radiance: (face: string, u: number, v: number) => number, n = 8): CellPatches {
  return {
    enclosure: "cell",
    size_m: [1, 1, 1],
    faces: ["x_min", "x_max", "y_min", "y_max", "floor", "ceiling"].map((face) => ({
      face,
      divisions: [n, n],
      radiance: Array.from({ length: n * n }, (_, i) => radiance(face, (i % n) / n, Math.floor(i / n) / n)),
    })),
  } as CellPatches;
}

const AXES: [number, number, number][] = [
  [1, 0, 0],
  [-1, 0, 0],
  [0, 1, 0],
  [0, -1, 0],
  [0, 0, 1],
  [0, 0, -1],
];

describe("the walls' light probe", () => {
  it("finds the wall a direction meets, and its patch", () => {
    const p = patches((face, u, v) => (face === "ceiling" ? 10 + u + 10 * v : face === "x_max" ? 2 : 1));
    // Straight up from the centre: the ceiling's middle patch (u, v = 4/8).
    expect(wallRadianceAlong(BOX, p, [0, 0, 0.5], [0, 0, 1])).toBeCloseTo(10 + 0.5 + 5, 12);
    expect(wallRadianceAlong(BOX, p, [0, 0, 0.5], [1, 0, 0])).toBe(2);
    // An open face sends nothing.
    const open = { ...p, faces: p.faces.filter((f) => f.face !== "x_max") };
    expect(wallRadianceAlong(BOX, open, [0, 0, 0.5], [1, 0, 0])).toBe(0);
  });

  it("gives a uniform box's light, πL, to every direction", () => {
    const sh = wallsProbe(
      BOX,
      patches(() => 3),
      pose([0, 0, 0]),
      [0.1, -0.2, 0.3],
    );
    for (const n of AXES) expect(shIrradiance(sh, n)).toBeCloseTo(3 * Math.PI, 1);
  });

  it("turns with the enclosure", () => {
    // Only the ceiling glows; the box turned a quarter about +X puts it on world +Y.
    const p = patches((face) => (face === "ceiling" ? 5 : 0));
    const s = Math.SQRT1_2;
    const sh = wallsProbe(BOX, p, pose([0, 0, 0], [-s, 0, 0, s]), [0, 0.5, 0]);
    expect(shIrradiance(sh, [0, 1, 0])).toBeGreaterThan(5 * shIrradiance(sh, [0, 0, 1]));
  });

  it("agrees with the kernel's irradiance from the solved white cell", () => {
    const doc = JSON.parse(readFileSync(resolve(ROOT, "examples/white_cell_ur5e/scene.json"), "utf8")) as SceneSpec;
    const scene: SceneSpec = { version: doc.version, enclosures: doc.enclosures, lights: doc.lights } as SceneSpec;
    const session = new EtendueScene(scene, []);
    try {
      const baked = session.bake({ version: 1, dt: 0.01, steps: [] });
      const frames = framesAt(baked, 0);
      session.solveCell(frames, 16);
      const solved = session.cellPatches()!;
      const enclosure = scene.enclosures![0]!;
      const cell = frames[enclosure.id]!;
      // Where the white cell's card is, and the middle of the box.
      for (const at of [
        [0.45, 0.15, 0.05],
        [0.3, 0.1, 0.5],
      ] as [number, number, number][]) {
        const sh = wallsProbe(enclosure, solved, cell, at);
        const points = AXES.flatMap((n) => [...at, ...n]);
        const kernel = session.cellIrradiance(frames, points)!;
        AXES.forEach((n, i) => {
          const walls = kernel[2 * i + 1]!;
          // Order 2 and the sampled patches: within 1.2 % on this cell (measured), 3 % allowed.
          expect(Math.abs(shIrradiance(sh, n) / walls - 1)).toBeLessThan(0.03);
        });
      }
    } finally {
      session.free();
    }
    // The solve takes seconds on a busy machine.
  }, 30_000);
});
