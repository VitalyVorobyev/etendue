import { describe, expect, it } from "vitest";

import { DEFAULT_PART_GREY, partMaterial } from "./PartMeshes";

describe("a part's material", () => {
  it("is a matte grey of its reflectance, the renderer's grey without one", () => {
    const m = partMaterial(0.5);
    expect([m.color.r, m.color.g, m.color.b]).toEqual([0.5, 0.5, 0.5]);
    expect([m.roughness, m.metalness]).toEqual([1, 0]);
    expect(partMaterial(undefined).color.r).toBe(DEFAULT_PART_GREY);
    expect(partMaterial(null).color.g).toBe(DEFAULT_PART_GREY);
  });
});
