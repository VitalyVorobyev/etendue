import type { BakedScenario, Iso3Schema, LightSpec, SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { KEY_AZIMUTH, KEY_MAX_TILT, KEY_TILT, keyDirection, keyLight, sceneBounds } from "./keyLight";

type V = [number, number, number];

const at = (translation: V): Iso3Schema => ({ rotation: [0, 0, 0, 1], translation });

function light(id: string, power = 10): LightSpec {
  return {
    id,
    parent: "world",
    parent_se3_self: at([0, 0, 0]),
    power_w: power,
    color: [1, 1, 1],
    shape: { type: "area", size_m: [0.1, 0.1] },
  };
}

const tilt = (d: V) => Math.acos(d[2]);
const azimuth = (d: V) => Math.atan2(d[1], d[0]);

describe("the view's key light", () => {
  it("stands over lights all round the cell at its least tilt, from its own azimuth", () => {
    const lights = ["a", "b", "c", "d"].map((id) => light(id));
    const positions = new Map<string, V>([
      ["a", [0.5, 0, 1]],
      ["b", [-0.5, 0, 1]],
      ["c", [0, 0.5, 1]],
      ["d", [0, -0.5, 1]],
    ]);
    const d = keyDirection(lights, positions, [0, 0, 0.4]);
    expect(Math.hypot(...d)).toBeCloseTo(1, 12);
    expect(tilt(d)).toBeCloseTo(KEY_TILT, 12);
    expect(azimuth(d)).toBeCloseTo(KEY_AZIMUTH, 12);
  });

  it("leans toward an overhead light off to one side, its tilt clamped", () => {
    const d = keyDirection([light("a")], new Map([["a", [2, 0, 0.5] as V]]), [0, 0, 0.4]);
    expect(azimuth(d)).toBeCloseTo(0, 12);
    expect(tilt(d)).toBeCloseTo(KEY_MAX_TILT, 12);
    // Power weighs the lights: the stronger one wins the azimuth.
    const both = keyDirection(
      [light("a", 1), light("b", 9)],
      new Map<string, V>([
        ["a", [1, 0, 1.4]],
        ["b", [0, 1, 1.4]],
      ]),
      [0, 0, 0.4],
    );
    expect(azimuth(both)).toBeGreaterThan(Math.PI / 4);
  });

  it("never comes from below: a light table under the scene gives the default key", () => {
    const d = keyDirection([light("table")], new Map([["table", [0.4, 0, 0] as V]]), [0.3, 0, 0.3]);
    expect(d[2]).toBeGreaterThan(0);
    expect(tilt(d)).toBeCloseTo(KEY_TILT, 12);
    expect(keyDirection([light("off", 0)], new Map([["off", [0, 0, 2] as V]]), [0, 0, 0])).toEqual(d);
  });

  it("its shadow covers every frame over the program and the enclosure", () => {
    const scene = {
      version: 1,
      enclosures: [
        { id: "cell", parent: "world", parent_se3_self: at([0, 0, -0.2]), size_m: [1, 1, 1], reflectance: 0.9 },
      ],
    } as unknown as SceneSpec;
    const baked: BakedScenario = {
      version: 1,
      dt: 0.01,
      frames: ["cell", "tool"],
      robots: [],
      samples: [
        { t: 0, joint_positions: [], world_se3_frame: [at([0, 0, -0.2]), at([0.2, 0, 0.3])] },
        { t: 0.01, joint_positions: [], world_se3_frame: [at([0, 0, -0.2]), at([0.3, 0.1, 0.5])] },
      ],
    };
    const { centre, radius } = sceneBounds(scene, baked, 0);
    centre.forEach((c, i) => expect(c).toBeCloseTo([0, 0, 0.3][i]!, 12));
    expect(radius).toBeCloseTo(Math.sqrt(3) / 2, 12);
    expect(sceneBounds(scene, { ...baked, samples: [] }, 0.3)).toEqual({ centre: [0, 0, 0], radius: 0.3 });
    expect(keyLight(scene, baked).bounds.radius).toBeGreaterThan(radius);
  });
});
