import type { BakedScenario, CellPatches, Iso3Schema, LightSpec, TargetSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { WHITE_KEY, exposureFor, meterWhite } from "./exposure";
import { LightingStore, exposureOf, targetExposure } from "./store";
import { BRIGHT_KEY, PAINT_WHITE, VIEW_GAIN, brightestMatte, viewExposure, viewScale, wallsKey } from "./viewExposure";

const IDENTITY: Iso3Schema = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };

function patches(radiance: number[]): CellPatches {
  return {
    enclosure: "cell",
    size_m: [1, 1, 1],
    faces: [
      { face: "floor", divisions: [2, 2], radiance: radiance.slice(0, 4) },
      { face: "ceiling", divisions: [2, 2], radiance: radiance.slice(4) },
    ],
  };
}

describe("the view's exposure", () => {
  it("keys the walls on a high quantile of their patches, open faces left out", () => {
    expect(wallsKey(null)).toBeNull();
    expect(wallsKey(patches([0, 0, 0, 0, 0, 0, 0, 0]))).toBeNull();
    // Eight lit patches 1…8: the quantile skips the hot spots at the top.
    const key = wallsKey(patches([1, 2, 3, 4, 5, 6, 7, 8]))!;
    expect(key).toBeGreaterThanOrEqual(5);
    expect(key).toBeLessThan(8);
    // An open face (radiance 0) does not pull it down.
    expect(wallsKey(patches([4, 4, 4, 4, 0, 0, 0, 0]))).toBe(4);
  });

  it("the brightest matte surface is the larger lit radiance", () => {
    expect(brightestMatte(null, undefined, 0)).toBeNull();
    expect(brightestMatte(2, null, 3)).toBe(3);
    expect(brightestMatte(Number.NaN, 1)).toBe(1);
  });

  it("caps the view so the brightest surface lands at the bright key, never above the shared exposure", () => {
    // A 0.2 white and 0.9 walls under one light: the walls are 4.5 times the white.
    const metered = 0.1;
    const brightest = 4.5 * metered;
    const scale = viewScale(metered, brightest, VIEW_GAIN);
    const exposure = VIEW_GAIN * exposureFor(metered) * scale;
    expect(exposure * brightest).toBeCloseTo(BRIGHT_KEY, 12);
    // A surface already below the key: the shared exposure, unchanged.
    expect(viewScale(metered, 0.5 * metered, VIEW_GAIN)).toBe(1);
    expect(viewScale(null, brightest, VIEW_GAIN)).toBe(1);
    expect(viewScale(metered, null, VIEW_GAIN)).toBe(1);
  });

  it("a locked exposure keeps the cap's ratio, so a light's power still shows in the view", () => {
    const store = new LightingStore({
      auto: true,
      ev: 0,
      metered: 0.1,
      walls: null,
      brightest: 0.45,
      stripe: null,
      frame: "target",
      others: false,
    });
    const auto = viewExposure(store.get());
    expect(auto * 0.45).toBeCloseTo(BRIGHT_KEY, 12);
    // The previews keep the target-keyed exposure.
    expect(exposureOf(store.get())).toBeCloseTo(WHITE_KEY / 0.1, 12);
    store.set({ auto: false });
    expect(viewExposure(store.get())).toBeCloseTo(auto, 9);
    // Twice the power: both radiances double, the locked view draws everything twice as bright.
    store.set({ metered: 0.2, brightest: 0.9 });
    expect(viewExposure(store.get())).toBeCloseTo(auto, 9);
    expect(viewExposure(store.get()) * 0.9).toBeCloseTo(2 * BRIGHT_KEY, 9);
    expect(targetExposure(store.get())).toBeCloseTo(WHITE_KEY / 0.1, 9);
  });

  it("meters white paint lit as the target is", () => {
    const lights: LightSpec[] = [
      {
        id: "lamp",
        parent: "world",
        parent_se3_self: IDENTITY,
        power_w: 10,
        color: [1, 1, 1],
        shape: { type: "point", radius_m: 0 },
      },
    ];
    const targets: TargetSpec[] = [
      {
        id: "board",
        parent: "world",
        parent_se3_self: IDENTITY,
        geometry: { type: "rectangle", width: 0.1, height: 0.1 },
        surface: { white_reflectance: 0.2, black_reflectance: 0.02 },
      },
    ];
    const baked: BakedScenario = {
      version: 1,
      dt: 0.01,
      frames: ["lamp", "board"],
      robots: [],
      samples: [
        {
          t: 0,
          joint_positions: [],
          world_se3_frame: [{ rotation: [0, 0, 0, 1], translation: [0, 0, 0.5] }, IDENTITY],
          capture: { id: "a" },
        },
      ],
    };
    const white = meterWhite(lights, targets, baked)!;
    const paint = meterWhite(lights, targets, baked, 0, undefined, PAINT_WHITE)!;
    expect(paint / white).toBeCloseTo(PAINT_WHITE / 0.2, 12);
  });
});
