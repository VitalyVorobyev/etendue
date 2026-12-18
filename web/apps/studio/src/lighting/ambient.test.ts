import type { BakedScenario, Iso3Schema, SceneSpec, TargetSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { withAmbient } from "./ambient";
import { WHITE_KEY, exposureFor, meterWhite, whiteRadiance } from "./exposure";

const IDENTITY: Iso3Schema = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };

const TARGETS: TargetSpec[] = [
  {
    id: "board",
    parent: "world",
    parent_se3_self: IDENTITY,
    geometry: { type: "rectangle", width: 0.1, height: 0.1 },
    surface: { white_reflectance: 0.5, black_reflectance: 0.05 },
  },
];

const BAKED: BakedScenario = {
  version: 1,
  dt: 0.01,
  frames: ["board"],
  robots: [],
  samples: [{ t: 0, joint_positions: [], world_se3_frame: [IDENTITY], capture: { id: "a" } }],
};

describe("the scene's ambient light", () => {
  it("lights a white by ρ·L, with no light at all", () => {
    expect(whiteRadiance([], IDENTITY, 0.5, 0.2)).toBeCloseTo(0.1, 12);
    expect(whiteRadiance([], IDENTITY, 0.5)).toBe(0);
  });

  it("is metered and exposed at the key when it is the only light", () => {
    expect(meterWhite([], TARGETS, BAKED)).toBeNull();
    const white = meterWhite([], TARGETS, BAKED, 0.2)!;
    expect(white).toBeCloseTo(0.1, 12);
    expect(exposureFor(white) * white).toBeCloseTo(WHITE_KEY, 12);
  });

  it("is set, and removed at zero, without disturbing the rest", () => {
    const scene: SceneSpec = { version: 1, description: "cell" };
    const lit = withAmbient(scene, 0.25);
    expect(lit.ambient).toEqual({ radiance: 0.25, color: [1, 1, 1] });
    expect(lit.description).toBe("cell");
    const tinted = withAmbient({ ...lit, ambient: { radiance: 1, color: [1, 0.5, 0] } }, 2);
    expect(tinted.ambient).toEqual({ radiance: 2, color: [1, 0.5, 0] });
    expect("ambient" in withAmbient(lit, 0)).toBe(false);
    expect("ambient" in withAmbient(scene, 0)).toBe(false);
  });
});
