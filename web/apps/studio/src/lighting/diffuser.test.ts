import { describe, expect, it } from "vitest";

import { FACE_SHOULDER, faceRadiance, ringProfile, shoulder, taperAt, taperedArea } from "./diffuser";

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

describe("an annulus's soft edges", () => {
  const taper = { inner_width_m: 0.1, outer_width_m: 0.12 };

  it("rises from nothing at each edge to full over the edge's width, as a raised cosine", () => {
    expect(taperAt(0.16, 0.16, 0.42, taper)).toBe(0);
    expect(taperAt(0.21, 0.16, 0.42, taper)).toBeCloseTo(0.5, 12);
    expect(taperAt(0.3, 0.16, 0.42, taper)).toBe(1);
    expect(taperAt(0.36, 0.16, 0.42, taper)).toBeCloseTo(0.5, 12);
    expect(taperAt(0.5, 0.16, 0.42, taper)).toBe(0);
    // Without a taper, the ring is even.
    expect(taperAt(0.17, 0.16, 0.42, null)).toBe(1);
  });

  it("emits over the ring's area less half of each ramp, as a raised cosine integrates", () => {
    expect(taperedArea(0.16, 0.42, null)).toBeCloseTo(Math.PI * (0.42 ** 2 - 0.16 ** 2), 6);
    // What a ramp of width w at edge radius r0 loses: ∫₀ʷ (1 + cos(πd/w))/2 · 2π(r0 ± d) dd
    // = 2π(r0·w/2 ± (w²/4 − w²/π²)), + at the inner edge, − at the outer.
    const k = (w: number) => w * w * (0.25 - 1 / Math.PI ** 2);
    const full = Math.PI * (0.42 ** 2 - 0.16 ** 2);
    const lost = 2 * Math.PI * ((0.16 * 0.1) / 2 + k(0.1)) + 2 * Math.PI * ((0.42 * 0.12) / 2 - k(0.12));
    expect(taperedArea(0.16, 0.42, taper)).toBeCloseTo(full - lost, 6);
  });
});
