import type { SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { photometricDoc } from "./documents";
import { NO_OVERRIDES, lightKey, litScene, previewRequest, sameJoints } from "./preview";

const DOC = JSON.stringify({ exposure: { type: "fixed", exposure_s: 0.02 }, bits: 8 });

describe("the request", () => {
  const scene = {
    lights: [
      { id: "l1", power_w: 4 },
      { id: "l2", power_w: 2 },
    ],
  } as unknown as SceneSpec;

  it("applies the lights: off is no power, the light stays", () => {
    expect(litScene(scene, {})).toBe(scene);
    expect(litScene(scene, { l1: "off", l2: 3 }).lights).toEqual([
      { id: "l1", power_w: 0 },
      { id: "l2", power_w: 3 },
    ]);
  });

  it("knows a change of the light from one of the scene", () => {
    const key = lightKey(scene, NO_OVERRIDES, null);
    const moved = { ...scene, targets: [], lights: scene.lights!.map((l) => ({ ...l, parent: "rig" })) } as SceneSpec;
    expect(lightKey(moved, NO_OVERRIDES, null)).toBe(key);
    expect(lightKey(scene, { ...NO_OVERRIDES, lights: { l1: 4 } }, null)).toBe(key);
    expect(lightKey(scene, { ...NO_OVERRIDES, lights: { l1: "off" } }, null)).not.toBe(key);
    expect(lightKey(scene, { ...NO_OVERRIDES, exposureS: 0.01 }, null)).not.toBe(key);
    expect(lightKey(scene, NO_OVERRIDES, "/proj/p.json")).not.toBe(key);
    // Turning a film needs no render either.
    const film = { axis_rad: 0.5, transmittance: 0.8, extinction: 500 };
    const filmed = { ...scene, lights: scene.lights!.map((l) => ({ ...l, film })) };
    expect(lightKey(filmed, NO_OVERRIDES, null)).not.toBe(key);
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
