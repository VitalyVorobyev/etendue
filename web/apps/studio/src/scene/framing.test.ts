import type { BakedScenario, SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { frameVolume, measuredFrames } from "./framing";

const at = (x: number, y: number, z: number) => ({ rotation: [0, 0, 0, 1], translation: [x, y, z] });

describe("opening framing", () => {
  it("looks at the middle of the measured frames at the captures, from far enough to see them all", () => {
    const baked = {
      frames: ["world", "rig", "board", "light"],
      samples: [
        { t: 0, world_se3_frame: [at(0, 0, 0), at(9, 9, 9), at(0, 0, 0), at(5, 5, 5)] },
        { t: 1, capture: { id: "c0" }, world_se3_frame: [at(0, 0, 0), at(0.4, 0, 0.6), at(0.4, 0, 0.2), at(3, 3, 3)] },
        { t: 2, capture: { id: "c1" }, world_se3_frame: [at(0, 0, 0), at(0.6, 0, 0.6), at(0.4, 0, 0.2), at(3, 3, 3)] },
      ],
    } as unknown as BakedScenario;
    const scene = { rigs: [{ id: "rig" }], targets: [{ id: "board" }] } as unknown as SceneSpec;
    expect(measuredFrames(scene)).toEqual(["rig", "board"]);
    const f = frameVolume(baked, measuredFrames(scene))!;
    // The light and the off-capture sample are left out.
    expect(f.target[0]).toBeCloseTo(0.5, 12);
    expect(f.target[2]).toBeCloseTo(0.4, 12);
    const d = Math.hypot(f.eye[0] - f.target[0], f.eye[1] - f.target[1], f.eye[2] - f.target[2]);
    expect(d).toBeGreaterThan(0.15 / Math.sin(Math.PI / 8));
    // Front right, above.
    expect(f.eye[0]).toBeGreaterThan(f.target[0]);
    expect(f.eye[1]).toBeLessThan(f.target[1]);
    expect(f.eye[2]).toBeGreaterThan(f.target[2]);
    expect(frameVolume(baked, ["nothing"])).toBeNull();
  });

  it("sees a light's face edge-on rather than head-on", () => {
    // A ring facing +X at the volume: the default view (front right) looks partly into it.
    const s = Math.SQRT1_2;
    const baked = {
      frames: ["world", "board", "ring"],
      samples: [
        {
          t: 0,
          capture: { id: "c0" },
          world_se3_frame: [at(0, 0, 0), at(0, 0, 0), { rotation: [0, s, 0, s], translation: [0, 0, 0] }],
        },
      ],
    } as unknown as BakedScenario;
    const free = frameVolume(baked, ["board"])!;
    const f = frameVolume(baked, ["board"], ["ring"])!;
    expect(f.eye).not.toEqual(free.eye);
    // The ring's normal is +X: the view runs nearly across it.
    const d = Math.hypot(...f.eye);
    expect(Math.abs(f.eye[0] / d)).toBeLessThan(0.2);
  });
});
