import type { SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { photometricDoc } from "./documents";
import { NO_OVERRIDES, litScene, previewRequest, sameJoints } from "./preview";

const DOC = JSON.stringify({ exposure: { type: "fixed", exposure_s: 0.02 }, bits: 8 });

describe("the request", () => {
  const scene = {
    lights: [
      { id: "l1", power_w: 4 },
      { id: "l2", power_w: 2 },
    ],
  } as unknown as SceneSpec;

  it("applies the lights: off leaves the scene, a power replaces it", () => {
    expect(litScene(scene, {})).toBe(scene);
    expect(litScene(scene, { l1: "off", l2: 3 }).lights).toEqual([{ id: "l2", power_w: 3 }]);
  });

  it("is one capture at the joints, with only the overrides set", () => {
    const document = photometricDoc("p.json", "/proj/p.json", DOC)!;
    const request = previewRequest({
      scene,
      origin: "/proj/cell/scene.json",
      dt: 0.01,
      robots: ["r1"],
      joints: [[1, 2, 3]],
      output: "/proj/datasets/_preview/cell",
      document,
      overrides: { ...NO_OVERRIDES, laserGain: 2 },
      quality: "final",
    });
    expect(request.photometric).toEqual({ document: "/proj/p.json", laserGain: 2 });
    expect(request.samples).toBe(256);
    expect(request.supersample).toBe(2);
    expect(request.scenario.steps).toEqual([
      { type: "ptp_joints", robot: "r1", q: [1, 2, 3], speed_scale: 1 },
      { type: "capture", id: "preview" },
    ]);
  });

  it("knows the pose by its joints", () => {
    expect(sameJoints([[1, 2]], [[1, 2 + 1e-12]])).toBe(true);
    expect(sameJoints([[1, 2]], [[1, 2.001]])).toBe(false);
    expect(sameJoints([[1, 2]], [])).toBe(false);
  });
});
