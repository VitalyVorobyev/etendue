import type { SceneSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import {
  faceMode,
  setEnclosureReflectance,
  setFaceMode,
  setFaceReflectance,
  setPartReflectance,
} from "./enclosureEdit";

const pose = { rotation: [0, 0, 0, 1], translation: [0, 0, 0] };

const scene = {
  enclosures: [{ id: "cell", parent: "world", parent_se3_self: pose, size_m: [1, 1, 1], reflectance: 0.9 }],
  parts: [{ id: "stand", parent: "world", parent_se3_self: pose, mesh: "m.glb", reflectance: 0.5 }],
} as unknown as SceneSpec;
const cell = (s: SceneSpec) => s.enclosures![0]!;

describe("enclosure edits", () => {
  it("clamps the overall reflectance below 1", () => {
    expect(cell(setEnclosureReflectance(scene, "cell", 1)).reflectance).toBe(0.99);
    expect(cell(setEnclosureReflectance(scene, "cell", -1)).reflectance).toBe(0);
  });

  it("sets a face open, matte or back to the walls, and drops an empty faces object", () => {
    const open = setFaceMode(scene, "cell", "floor", "open");
    expect(cell(open).faces).toEqual({ floor: { type: "open" } });
    expect(faceMode(cell(open), "floor")).toBe("open");
    const matte = setFaceMode(open, "cell", "floor", "matte");
    expect(cell(matte).faces).toEqual({ floor: { type: "matte", reflectance: 0.9 } });
    const dark = setFaceReflectance(matte, "cell", "floor", 0.1);
    expect(cell(dark).faces?.floor).toEqual({ type: "matte", reflectance: 0.1 });
    const back = setFaceMode(dark, "cell", "floor", "inherit");
    expect("faces" in cell(back)).toBe(false);
  });

  it("sets and clears a part's reflectance", () => {
    expect(setPartReflectance(scene, "stand", 0.8).parts![0]!.reflectance).toBe(0.8);
    expect("reflectance" in setPartReflectance(scene, "stand", null).parts![0]!).toBe(false);
  });
});
