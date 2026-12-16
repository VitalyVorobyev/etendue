import { describe, expect, it } from "vitest";

import { FACE_SHOULDER, faceRadiance, ringProfile, shoulder } from "./diffuser";

describe("emitter face", () => {
  it("rolls off below the shoulder, linear when dim", () => {
    expect(shoulder(0)).toBe(0);
    expect(shoulder(1e-4)).toBeCloseTo(1e-4, 6);
    expect(shoulder(1e6)).toBeLessThan(FACE_SHOULDER);
    expect(shoulder(2)).toBeGreaterThan(shoulder(1));
  });

  it("is drawn so its exposed level is on the shoulder, whatever the exposure", () => {
    for (const e of [0.01, 1, 100]) expect(faceRadiance(5000, e) * e).toBeLessThan(FACE_SHOULDER);
    expect(faceRadiance(10, 0)).toBe(0);
  });

  it("is brightest mid-ring, soft at both edges", () => {
    expect(ringProfile(0.5)).toBeCloseTo(1, 12);
    expect(ringProfile(0)).toBeCloseTo(0.35, 12);
    expect(ringProfile(1)).toBeCloseTo(0.35, 6);
    expect(ringProfile(0.25)).toBeLessThan(1);
  });
});
