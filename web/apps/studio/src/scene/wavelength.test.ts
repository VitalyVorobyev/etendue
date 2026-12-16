import { describe, expect, it } from "vitest";

import { wavelengthColor } from "./wavelength";

describe("wavelength colour", () => {
  it("red, green and blue lasers look so, at full scale", () => {
    expect(wavelengthColor(650)).toEqual([1, 0, 0]);
    const [r, g, b] = wavelengthColor(520);
    expect(g).toBe(1);
    expect(r).toBeLessThan(0.2);
    expect(b).toBe(0);
    expect(wavelengthColor(450)[2]).toBe(1);
    expect(Math.max(...wavelengthColor(405))).toBe(1);
  });
});
