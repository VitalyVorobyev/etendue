import type { SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import {
  type Annulus,
  IDENTITY,
  MIN_RING_WIDTH_M,
  addEntity,
  childrenOf,
  entityOf,
  newEntity,
  newLightTable,
  removeEntity,
  removeRobot,
  renameEntity,
  setReflectance,
  setRingRadius,
  uniqueId,
  updateEntity,
} from "./edit";

const scene: SceneSpec = {
  version: 1,
  robots: [{ id: "ur5e", parent: "world", parent_se3_self: IDENTITY, manifest: "robot.json" }],
  rigs: [{ id: "rig", parent: "ur5e/tool0", parent_se3_self: IDENTITY }],
  frames: [{ id: "plate", parent: "world", parent_se3_self: IDENTITY }],
  lasers: [
    {
      id: "laser",
      parent: "rig",
      parent_se3_self: IDENTITY,
      fan_half_angle: 0.3,
      fan_length: 1,
      wavelength_nm: 660,
      beam_waist_m: 0.0005,
    },
  ],
};

describe("scene edits", () => {
  it("makes fresh ids", () => {
    expect(uniqueId(scene, "cam")).toBe("cam");
    expect(uniqueId(scene, "rig")).toBe("rig_2");
    const withCam = addEntity(scene, "cameras", newEntity(scene, "cameras", "rig"));
    expect(entityOf(withCam, "cam")?.parent).toBe("rig");
    expect(newEntity(withCam, "cameras", "rig").id).toBe("cam_2");
  });

  it("updates one entity and shares the rest", () => {
    const moved = updateEntity(scene, "plate", (e) => ({
      ...e,
      parent_se3_self: { ...e.parent_se3_self, translation: [1, 0, 0] },
    }));
    expect(entityOf(moved, "plate")?.parent_se3_self.translation).toEqual([1, 0, 0]);
    expect(moved.rigs).toBe(scene.rigs);
    expect(scene.frames?.[0]?.parent_se3_self.translation).toEqual([0, 0, 0]);
    expect(updateEntity(scene, "nope", (e) => e)).toBe(scene);
  });

  it("removes an entity with what hangs on it", () => {
    expect(childrenOf(scene, "rig")).toEqual(["laser"]);
    const gone = removeEntity(scene, "rig");
    expect(gone.rigs).toEqual([]);
    expect(gone.lasers).toEqual([]);
    expect(gone.frames).toBe(scene.frames);
  });

  it("renames an entity and the parents that name it", () => {
    const renamed = renameEntity(scene, "rig", "head");
    expect(renamed?.rigs?.[0]?.id).toBe("head");
    expect(renamed?.lasers?.[0]?.parent).toBe("head");
    expect(renameEntity(scene, "rig", "plate")).toBeNull();
    expect(renameEntity(scene, "rig", " ")).toBeNull();
    expect(renameEntity(scene, "rig", "rig")).toBe(scene);
  });

  it("removes a robot with what it carries and the steps that move it", () => {
    const { scene: gone, scenario } = removeRobot(
      scene,
      {
        version: 1,
        dt: 0.01,
        steps: [{ type: "ptp_joints", robot: "ur5e", q: [0, 0, 0, 0, 0, 0], speed_scale: 1 }, { type: "capture" }],
      },
      "ur5e",
    );
    expect(gone.robots).toEqual([]);
    expect(gone.rigs).toEqual([]);
    expect(gone.lasers).toEqual([]);
    expect(gone.frames).toBe(scene.frames);
    expect(scenario?.steps).toEqual([{ type: "capture" }]);
  });

  it("adds a light table at the world origin, emitting along +Z", () => {
    const light = newLightTable(scene);
    expect(light).toEqual({
      id: "light_table",
      parent: "world",
      parent_se3_self: IDENTITY,
      power_w: 50,
      color: [1, 1, 1],
      shape: { type: "annulus", inner_radius_m: 0.125, outer_radius_m: 0.35 },
    });
    expect(newLightTable(addEntity(scene, "lights", light)).id).toBe("light_table_2");
  });

  it("keeps a ring's inner radius below its outer one", () => {
    const ring: Annulus = { type: "annulus", inner_radius_m: 0.125, outer_radius_m: 0.35 };
    expect(setRingRadius(ring, "inner", 0.2).inner_radius_m).toBe(0.2);
    expect(setRingRadius(ring, "inner", 0.5).inner_radius_m).toBeCloseTo(0.35 - MIN_RING_WIDTH_M, 12);
    expect(setRingRadius(ring, "inner", -1).inner_radius_m).toBe(0);
    expect(setRingRadius(ring, "outer", 0.1).outer_radius_m).toBeCloseTo(0.125 + MIN_RING_WIDTH_M, 12);
    expect(setRingRadius(ring, "outer", 0.4)).toEqual({ ...ring, outer_radius_m: 0.4 });
  });

  it("keeps a surface's black reflectance at most its white", () => {
    const s = { white_reflectance: 0.72, black_reflectance: 0.05 };
    expect(setReflectance(s, "white", 0.03)).toEqual({ white_reflectance: 0.03, black_reflectance: 0.03 });
    expect(setReflectance(s, "white", 1.5)).toEqual({ white_reflectance: 1, black_reflectance: 0.05 });
    expect(setReflectance(s, "black", 0.9)).toEqual({ white_reflectance: 0.72, black_reflectance: 0.72 });
    expect(setReflectance(s, "black", -0.1)).toEqual({ white_reflectance: 0.72, black_reflectance: 0 });
  });

  it("copies a library target's surface into a new target", () => {
    const surface = { white_reflectance: 0.2, black_reflectance: 0.025 };
    const geometry = { type: "rectangle" as const, width: 0.2, height: 0.15 };
    const target = newEntity(scene, "targets", "world", {
      target: { version: 2, id: "eink", name: "E-Ink", target: { geometry, surface } },
    });
    expect(target).toMatchObject({ geometry, surface });
    const plain = newEntity(scene, "targets", "world", {
      target: { version: 2, id: "plain", name: "Plain", target: { geometry } },
    });
    expect("surface" in plain).toBe(false);
  });
});
