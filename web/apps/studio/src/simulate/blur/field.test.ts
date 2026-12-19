import type { BlurField } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import {
  fieldPixels,
  gridFor,
  legendTicks,
  outlineReach,
  paperEdge,
  pixelUnder,
  polylinePoints,
  principalAxes,
  sigmaMap,
  sigmaRange,
  unit,
} from "./field";

/** A 3 × 1 field: on the paper, on the plane off it, and nothing. */
function field(): BlurField {
  const nan = NaN;
  return {
    nx: 3,
    ny: 1,
    width: 100,
    height: 50,
    gaussian_sigma_px: 0.3,
    nodes: new Float64Array([1, 0, 1, 0, 0, 3, 16, 0, 16, 0, 0, 1, nan, nan, nan, nan, nan, 0]),
  };
}

describe("blur field maths", () => {
  it("makes the total σ from the covariance and the Gaussian, NaN where nothing is seen", () => {
    const s = sigmaMap(field());
    expect(s[0]).toBeCloseTo(Math.sqrt(1 + 0.09), 12);
    expect(s[1]).toBeCloseTo(Math.sqrt(16 + 0.09), 12);
    expect(s[2]).toBeNaN();
  });

  it("spans the legend over the paper only, else over the plane", () => {
    const f = field();
    const s = sigmaMap(f);
    const r = sigmaRange(f, s)!;
    expect(r.min).toBe(r.max);
    expect(r.max).toBeCloseTo(Math.sqrt(1.09), 12);
    f.nodes[5] = 1;
    expect(sigmaRange(f, s)).toEqual({ min: Math.sqrt(1.09), max: Math.sqrt(16.09) });
    f.nodes.fill(NaN);
    f.nodes[5] = 0;
    f.nodes[11] = 0;
    expect(sigmaRange(f, sigmaMap(f))).toBeNull();
  });

  it("colours low σ faint and high σ opaque in one hue, dims off the paper, leaves the unseen clear", () => {
    const f = field();
    f.nodes[11] = 3;
    const px = fieldPixels(f, sigmaMap(f), { min: 1, max: 4 }, [10, 20, 30]);
    expect(Array.from(px.slice(0, 3))).toEqual([10, 20, 30]);
    expect(px[3]).toBeLessThan(60);
    expect(px[7]).toBe(255);
    f.nodes[11] = 1;
    expect(fieldPixels(f, sigmaMap(f), { min: 1, max: 4 }, [10, 20, 30])[7]).toBe(Math.round(255 * 0.45));
    expect(px[11]).toBe(0);
    expect([...fieldPixels(f, sigmaMap(f), null, [1, 2, 3])].every((v) => v === 0)).toBe(true);
  });

  it("clamps and handles a degenerate range", () => {
    expect(unit(5, { min: 1, max: 3 })).toBe(1);
    expect(unit(0, { min: 1, max: 3 })).toBe(0);
    expect(unit(2, { min: 2, max: 2 })).toBe(0.5);
  });

  it("labels the legend's ends and middle with numbers", () => {
    expect(legendTicks({ min: 0.5, max: 2.5 }).map((t) => t.label)).toEqual(["0.50", "1.50", "2.50"]);
    expect(legendTicks({ min: 2, max: 14 }).map((t) => t.label)).toEqual(["2.00", "8.00", "14.0"]);
  });

  it("finds a covariance's principal axes", () => {
    const iso = principalAxes([4, 0, 4]);
    expect(iso.major).toBeCloseTo(2, 12);
    expect(iso.minor).toBeCloseTo(2, 12);
    const long = principalAxes([9, 0, 1]);
    expect([long.major, long.minor, long.angleDeg]).toEqual([3, 1, 0]);
    const diagonal = principalAxes([5, 4, 5]);
    expect(diagonal.major).toBeCloseTo(3, 12);
    expect(diagonal.minor).toBeCloseTo(1, 12);
    expect(diagonal.angleDeg).toBeCloseTo(45, 12);
  });

  it("maps a point of the map to a pixel (centres at integers), null outside", () => {
    const image = { width: 1280, height: 1024 };
    const box = { w: 320, h: 256 };
    expect(pixelUnder(0, 0, box, image)).toEqual([-0.5, -0.5]);
    expect(pixelUnder(160, 128, box, image)).toEqual([639.5, 511.5]);
    expect(pixelUnder(-1, 5, box, image)).toBeNull();
    expect(gridFor(1280, 1024)).toEqual({ nx: 64, ny: 51 });
  });

  it("writes a focus line as polyline points and sizes a kernel's drawing", () => {
    expect(polylinePoints(new Float64Array([1, 2, 3.25, 4]))).toBe("1.0,2.0 3.3,4.0");
    expect(
      outlineReach([
        [1, -3],
        [2, 0.5],
      ]),
    ).toBe(3);
    expect(outlineReach([])).toBe(0.5);
  });

  it("outlines the paper where its nodes meet others", () => {
    const f = field();
    // Node 0 on the paper, nodes 1 and 2 not: one vertical step between 0 and 1, the row's top and bottom of node 0.
    const edge = paperEdge(f);
    const vertical = edge.filter(([x0, , x1]) => x0 === x1);
    expect(vertical).toHaveLength(2);
    expect(vertical.map(([x]) => x)).toEqual([-24.75, 24.75]);
    expect(edge.filter(([, y0, , y1]) => y0 === y1)).toHaveLength(2);
    const none = field();
    none.nodes.fill(NaN);
    for (let n = 0; n < 3; n++) none.nodes[n * 6 + 5] = 0;
    expect(paperEdge(none)).toEqual([]);
  });
});
