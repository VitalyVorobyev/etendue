import { describe, expect, it } from "vitest";

import { BACKDROPS, agxGrey, floorFade, radianceFor, sweepShade } from "./backdropShade";

describe("the view's backdrop", () => {
  it("inverts three.js's AgX for a grey", () => {
    // AgX draws mid grey (0.18) near the display's middle, and rises with the radiance.
    expect(agxGrey(0.18)).toBeGreaterThan(0.4);
    expect(agxGrey(0.18)).toBeLessThan(0.6);
    expect(agxGrey(1)).toBeGreaterThan(agxGrey(0.5));
    for (const shade of [0.07, 0.2, 0.5, 0.74, 0.9]) expect(agxGrey(radianceFor(shade))).toBeCloseTo(shade, 9);
  });

  it("grades the sweep from the horizon's shade to the zenith's, clamped", () => {
    for (const b of Object.values(BACKDROPS)) {
      expect(sweepShade(b, 0)).toBe(b.horizon);
      expect(sweepShade(b, 1)).toBe(b.zenith);
      expect(sweepShade(b, -1)).toBe(b.horizon);
      expect(sweepShade(b, 0.25)).toBeCloseTo(b.horizon + 0.5 * (b.zenith - b.horizon), 12);
    }
  });

  it("fades the floor past the cell, and well before the sweep", () => {
    expect(floorFade(0.3)).toEqual({ inner: 2, outer: 8 });
    const wide = floorFade(2);
    expect(wide.inner).toBe(4);
    expect(wide.outer).toBe(16);
  });
});
