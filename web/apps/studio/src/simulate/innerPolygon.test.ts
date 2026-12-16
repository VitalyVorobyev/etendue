import { describe, expect, it } from "vitest";

import type { Line2 } from "../scene/laserGeometry";
import { innerPolygon } from "./innerPolygon";

/** The line at distance `r` from the origin whose normal points at angle `a`. */
function tangent(r: number, a: number): Line2 {
  return { point: [r * Math.cos(a), r * Math.sin(a)], dir: [-Math.sin(a), Math.cos(a)] };
}

describe("inner polygon", () => {
  it("six tangents of a circle close a regular hexagon, a side on each", () => {
    const lines = Array.from({ length: 6 }, (_, i) => tangent(0.02, (i * Math.PI) / 3));
    const poly = innerPolygon(lines);
    expect(poly.ok).toBe(true);
    if (!poly.ok) return;
    expect(poly.vertices).toHaveLength(6);
    expect([...poly.sides].sort((a, b) => a - b)).toEqual([0, 1, 2, 3, 4, 5]);
    expect(poly.inner).toBeCloseTo(0.02, 12);
    // A regular hexagon's vertices lie at r / cos 30°.
    for (const [x, y] of poly.vertices) expect(Math.hypot(x, y)).toBeCloseTo(0.02 / Math.cos(Math.PI / 6), 9);
  });

  it("the lines of a star close the inner polygon, whichever side they are given from", () => {
    const lines = Array.from({ length: 6 }, (_, i) => {
      const l = tangent(0.03, (i * Math.PI) / 3);
      return i % 2 ? { point: l.point, dir: [-l.dir[0], -l.dir[1]] as [number, number] } : l;
    });
    expect(innerPolygon(lines).ok).toBe(true);
  });

  it("says why there is none", () => {
    const three = Array.from({ length: 3 }, (_, i) => tangent(0.02, (i * Math.PI) / 3));
    // Three lines 60° apart, all on one side: open.
    expect(innerPolygon(three)).toEqual({ ok: false, reason: "The laser lines do not close around the rig axis" });
    const through = [tangent(0.02, 0), tangent(0.02, 2), tangent(0, 4)];
    expect(innerPolygon(through).ok).toBe(false);
    // A far line outside the triangle of three others bounds nothing.
    const extra = [...[0, 2.1, 4.2].map((a) => tangent(0.02, a)), tangent(0.5, 1)];
    expect(innerPolygon(extra)).toEqual({
      ok: false,
      reason: "Not every laser line bounds the polygon around the axis",
    });
    expect(innerPolygon(three.slice(0, 2)).ok).toBe(false);
  });
});
