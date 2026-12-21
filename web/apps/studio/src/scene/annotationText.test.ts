import type { LightSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { calloutLayout, lightCaption, prettify, rigCaption, sharedPrefix } from "./annotationText";

describe("the annotations' words", () => {
  it("reads an id as a label", () => {
    expect(prettify("rig6_cam0")).toBe("Rig6 cam0");
    expect(prettify("wash-x/min")).toBe("Wash x min");
    expect(prettify("")).toBe("");
  });

  it("says what a light is, how big and how strong", () => {
    const annulus = {
      shape: { type: "annulus", inner_radius_m: 0.16, outer_radius_m: 0.42 },
      power_w: 13.036,
    } as unknown as LightSpec;
    expect(lightCaption(annulus)).toBe("annulus r 160–420 mm · 13.0 W");
    const strip = { shape: { type: "area", size_m: [0.7, 0.01] }, power_w: 7.5 } as unknown as LightSpec;
    expect(lightCaption(strip)).toBe("area 700 × 10 mm · 7.5 W");
  });

  it("counts a rig's cameras and lasers", () => {
    expect(rigCaption(6, 6)).toBe("6 cameras · 6 lasers");
    expect(rigCaption(1, 0)).toBe("1 camera");
  });

  it("leaves out the prefix every part shares, to an underscore", () => {
    expect(sharedPrefix(["design_machine", "design_black", "design_diffuser"])).toBe("design_");
    expect(sharedPrefix(["design_door", "design_doors"])).toBe("design_");
    expect(sharedPrefix(["stand", "plate"])).toBe("");
    expect(sharedPrefix(["design_machine"])).toBe("");
  });
});

describe("the callouts' layout", () => {
  it("puts the left half in a column left of everything, the rest right, apart", () => {
    const points = [
      [-0.2, 0.1],
      [-0.1, 0.12],
      [0.1, 0.11],
      [0.3, -0.4],
    ] as const;
    const out = calloutLayout(points, 0.15, 0.1);
    expect(out.map((c) => c.side)).toEqual([-1, -1, 1, 1]);
    expect(out[0]!.x).toBeCloseTo(-0.3, 12);
    expect(out[2]!.x).toBeCloseTo(0.4, 12);
    // In each column, the higher thing's label above, at least the spacing apart.
    expect(out[1]!.y).toBeCloseTo(0.12, 12);
    expect(out[1]!.y - out[0]!.y).toBeGreaterThanOrEqual(0.15 - 1e-12);
    // A label with room stays at its thing's height.
    expect(out[3]!.y).toBeCloseTo(-0.4, 12);
  });

  it("keeps a crowded column on the screen", () => {
    const points = Array.from({ length: 8 }, (_, i) => [0.5, -0.9 + 0.001 * i] as const);
    const out = calloutLayout(points, 0.15);
    for (const c of out) {
      expect(c.y).toBeGreaterThanOrEqual(-0.92 - 1e-12);
      expect(c.y).toBeLessThanOrEqual(0.92 + 1e-12);
    }
  });
});
