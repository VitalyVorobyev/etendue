import { describe, expect, it } from "vitest";

import { type LightShape, SHAPES, setAnnulusRadius, setEdges, shapeAs } from "./lightShape";

const ring = { type: "annulus", inner_radius_m: 0.1, outer_radius_m: 0.3 } as const;

/** Whether a scene accepts the sizes of `s` (the kernel's rules). */
function accepted(s: LightShape): boolean {
  switch (s.type) {
    case "point":
      return s.radius_m >= 0;
    case "spot":
      return s.cone_angle > 0 && s.cone_angle < Math.PI && s.blend >= 0 && s.blend <= 1;
    case "area":
      return Math.min(...s.size_m) > 0;
    case "annulus":
      return s.inner_radius_m >= 0 && s.outer_radius_m > s.inner_radius_m;
    case "indirect_annular":
      return s.inner_radius_m > 0 && s.outer_radius_m > s.inner_radius_m;
  }
}

describe("light shapes", () => {
  it("turns any shape into any other, with sizes a scene accepts", () => {
    const starts: LightShape[] = [
      { type: "point", radius_m: 0 },
      { type: "spot", cone_angle: 1, blend: 0 },
      { type: "area", size_m: [0.01, 0.8] },
      ring,
      shapeAs("indirect_annular", ring),
    ];
    for (const start of starts)
      for (const { value } of SHAPES) {
        const s = shapeAs(value, start);
        expect(s.type).toBe(value);
        expect(accepted(s), `${start.type} as ${value}`).toBe(true);
      }
    expect(shapeAs("annulus", ring)).toBe(ring);
    expect(shapeAs("area", ring)).toEqual({ type: "area", size_m: [0.6, 0.6] });
  });

  it("keeps a ring's soft edges within its width, through a change of its radii too", () => {
    const soft = setEdges(ring, 0.05, 0.05);
    expect(soft.edge_taper).toEqual({ inner_width_m: 0.05, outer_width_m: 0.05 });
    expect(setEdges(soft, 0, 0)).toEqual(ring);
    const wide = setEdges(ring, 0.3, 0.1).edge_taper!;
    expect(wide.inner_width_m + wide.outer_width_m).toBeLessThanOrEqual(0.3 - 0.1);
    expect(wide.inner_width_m / wide.outer_width_m).toBeCloseTo(3);
    const narrow = setAnnulusRadius(soft, "outer", 0.12);
    const t = narrow.edge_taper!;
    expect(t.inner_width_m + t.outer_width_m).toBeLessThanOrEqual(narrow.outer_radius_m - narrow.inner_radius_m);
    expect(setAnnulusRadius(ring, "outer", 0.4)).not.toHaveProperty("edge_taper");
  });
});
