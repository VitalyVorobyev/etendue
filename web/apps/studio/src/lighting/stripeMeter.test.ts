import type { BakedScenario, SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { STRIPE_MIN_PX, stripeRadiance } from "../scene/laserGeometry";
import { laserPixelAngle, meterStripe } from "./stripeMeter";

const at = (rotation: number[], z: number) => ({ rotation, translation: [0, 0, z] });
/** A half turn about X: the laser's +Z (its sheet's centre ray) points down. */
const DOWN = [1, 0, 0, 0];

describe("stripe meter", () => {
  const scene = {
    cameras: [{ id: "cam", params: { intrinsics: { fx: 2000, fy: 2000, cx: 0, cy: 0 } } }],
    lasers: [
      {
        id: "laser",
        camera: "cam",
        fan_half_angle: 0.1,
        fan_length: 2,
        beam_waist_m: 1e-5,
        wavelength_nm: 650,
        power_w: 0.01,
      },
    ],
  } as unknown as SceneSpec;
  const baked = {
    frames: ["world", "laser", "board"],
    samples: [
      { t: 0, capture: { id: "c0" }, world_se3_frame: [at([0, 0, 0, 1], 0), at(DOWN, 0.5), at([0, 0, 0, 1], 0)] },
    ],
  } as unknown as BakedScenario;

  it("a pixel's angle comes from the laser's own camera", () => {
    expect(laserPixelAngle(scene, scene.lasers![0]!)).toBeCloseTo(1 / 2000, 15);
  });

  it("meters the stripe's radiance at its drawn width, two pixels when the beam is thinner", () => {
    const L = meterStripe(scene, [{ id: "board", half: [0.2, 0.2], white: 0.9 }], baked)!;
    // 0.5 m away, the fan spans 2·0.5·tan 0.1 on the board; two pixels there are 2·0.5/2000 m.
    const length = 2 * 0.5 * Math.tan(0.1);
    expect(L).toBeCloseTo(stripeRadiance(0.9, 0.01, length, (STRIPE_MIN_PX * 0.5) / 2000), 6);
    expect(meterStripe(scene, [], baked)).toBeNull();
  });
});
