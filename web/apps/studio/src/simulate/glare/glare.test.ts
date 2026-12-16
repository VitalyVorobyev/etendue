import type { Glare } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { fan } from "./Footprints";
import { cameraHue, summarise, veilRuns } from "./glare";

function glare(patch: Partial<Glare>): Glare {
  return {
    reflects: true,
    visible_area_m2: 0.01,
    footprint_area_m2: 0.04,
    overlap_fraction: 0,
    veiled_fraction: 0,
    radius_range_m: null,
    azimuth_deg: null,
    hard_edge: false,
    max_gradient: 0,
    contrast_min: 8,
    contrast_median: 8,
    contrast_unveiled: 8,
    tiers: { dark_field: true, edge_free: true, contrast: true },
    footprint: [],
    overlap: [],
    ...patch,
  };
}

describe("glare summary", () => {
  it("counts the views that see the pattern, and finds the worst", () => {
    const veiled = glare({
      overlap_fraction: 0.5,
      contrast_min: 1.4,
      tiers: { dark_field: false, edge_free: true, contrast: false },
    });
    const s = summarise([
      { sample: 3, capture: "c0", views: [{ camera: "a", glare: glare({}) }] },
      {
        sample: 9,
        capture: "c1",
        views: [
          { camera: "a", glare: veiled },
          { camera: "b", glare: glare({ visible_area_m2: 0, contrast_min: null }) },
        ],
      },
    ]);
    expect(s.views).toBe(2);
    expect(s.darkField).toBe(0.5);
    expect(s.edgeFree).toBe(1);
    expect(s.contrast).toBe(0.5);
    expect(s.worst).toEqual({ camera: "a", sample: 9, capture: "c1", contrast: 1.4 });
    expect(summarise([]).worst).toBeNull();
  });
});

describe("veil runs", () => {
  it("merges equal cells along a row and leaves out the unveiled and the unseen", () => {
    // 4 × 2 cells over a 400 × 200 image.
    const runs = veilRuns({ cols: 4, rows: 2, veil: [0, 127, 127, 255, 254, 254, 254, 254] }, 400, 200, 2);
    expect(runs).toEqual([
      { x: 100, y: 0, width: 200, height: 100, level: 0.5 },
      { x: 0, y: 100, width: 400, height: 100, level: 1 },
    ]);
  });

  it("never rounds a veil away", () => {
    expect(veilRuns({ cols: 1, rows: 1, veil: [1] }, 10, 10, 8)[0]!.level).toBe(1 / 8);
  });
});

describe("overlay drawing", () => {
  it("fans a convex polygon into triangles", () => {
    const square: [number, number, number][] = [
      [0, 0, 0],
      [1, 0, 0],
      [1, 1, 0],
      [0, 1, 0],
    ];
    expect(fan(square)).toEqual([0, 0, 0, 1, 0, 0, 1, 1, 0, 0, 0, 0, 1, 1, 0, 0, 1, 0]);
    expect(fan(square.slice(0, 2))).toEqual([]);
  });

  it("gives each camera its own hue", () => {
    const hues = new Set([0, 1, 2, 3, 4, 5].map((i) => cameraHue(i, 6)));
    expect(hues.size).toBe(6);
    expect(cameraHue(0, 6)).toMatch(/^hsl\(\d+, 70%, 55%\)$/);
  });
});
