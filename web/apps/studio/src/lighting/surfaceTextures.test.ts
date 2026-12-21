import { describe, expect, it } from "vitest";

import { detailAt, detailPixels, tileNoise } from "./surfaceTextures";

describe("the surface detail tiles", () => {
  it("wrap at the tile's edges, so the tile repeats without a seam", () => {
    for (const v of [0, 0.13, 0.5, 0.77]) {
      expect(tileNoise(0, v, 14, 14, 1)).toBeCloseTo(tileNoise(1, v, 14, 14, 1), 12);
      expect(tileNoise(v, 0, 14, 14, 1)).toBeCloseTo(tileNoise(v, 1, 14, 14, 1), 12);
    }
  });

  it("stay within [0, 1] and are the same every time", () => {
    for (const kind of ["peel", "brushed"] as const) {
      for (let i = 0; i < 50; i++) {
        const [fine, slow] = detailAt(kind, i / 50, (i * 7) / 50 - Math.floor((i * 7) / 50));
        expect(fine).toBeGreaterThanOrEqual(0);
        expect(fine).toBeLessThanOrEqual(1);
        expect(slow).toBeGreaterThanOrEqual(0);
        expect(slow).toBeLessThanOrEqual(1);
      }
      expect(detailPixels(kind, 16)).toEqual(detailPixels(kind, 16));
    }
  });

  it("brushed metal streaks along u: it changes faster across v than along u", () => {
    let alongU = 0;
    let alongV = 0;
    for (let i = 0; i < 200; i++) {
      const u = i / 200;
      alongU += Math.abs(detailAt("brushed", u + 0.002, 0.3)[0] - detailAt("brushed", u, 0.3)[0]);
      alongV += Math.abs(detailAt("brushed", 0.3, u + 0.002)[0] - detailAt("brushed", 0.3, u)[0]);
    }
    expect(alongV).toBeGreaterThan(5 * alongU);
  });

  it("packs relief in red, roughness in green, blue 0 and alpha 255", () => {
    const px = detailPixels("peel", 8);
    expect(px).toHaveLength(8 * 8 * 4);
    for (let i = 0; i < px.length; i += 4) {
      expect(px[i + 2]).toBe(0);
      expect(px[i + 3]).toBe(255);
    }
  });
});
