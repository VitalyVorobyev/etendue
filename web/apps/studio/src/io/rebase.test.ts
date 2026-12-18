import type { SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { rebasePaths } from "./rebase";

const scene = {
  version: 1,
  robots: [{ id: "arm", manifest: "../robots/arm/robot.json" }],
  parts: [
    { id: "stand", mesh: "meshes/stand.glb" },
    { id: "jig", mesh: "../meshes/jig.glb" },
  ],
} as unknown as SceneSpec;

describe("a scene saved elsewhere", () => {
  it("takes the written manifests and meshes by id", () => {
    const written = {
      ...scene,
      robots: [{ id: "arm", manifest: "../../robots/arm/robot.json" }],
      parts: [
        { id: "stand", mesh: "../cell/meshes/stand.glb" },
        { id: "jig", mesh: "../../meshes/jig.glb" },
      ],
    } as unknown as SceneSpec;
    const next = rebasePaths(scene, written);
    expect(next.robots?.[0]?.manifest).toBe("../../robots/arm/robot.json");
    expect(next.parts?.map((p) => p.mesh)).toEqual(["../cell/meshes/stand.glb", "../../meshes/jig.glb"]);
  });

  it("is the same scene when nothing moved, and keeps what the written one lacks", () => {
    expect(rebasePaths(scene, scene)).toBe(scene);
    const partial = { ...scene, robots: [], parts: [{ id: "stand", mesh: "x/stand.glb" }] } as unknown as SceneSpec;
    const next = rebasePaths(scene, partial);
    expect(next.robots).toBe(scene.robots);
    expect(next.parts?.map((p) => p.mesh)).toEqual(["x/stand.glb", "../meshes/jig.glb"]);
  });
});
