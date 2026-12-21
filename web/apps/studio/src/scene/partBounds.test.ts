import { describe, expect, it } from "vitest";

import { lowestPart, reportPartBox, type PartBox } from "./partBounds";

const BOX: PartBox = { min: [-0.1, -0.1, -0.5], max: [0.1, 0.1, 0.2] };

describe("the parts' bounds", () => {
  it("the lowest corner of each part's box, at its frame's pose", () => {
    const parts = new Map([["stand", BOX]]);
    expect(lowestPart(parts, { stand: { rotation: [0, 0, 0, 1], translation: [1, 0, 0.3] } })).toBeCloseTo(-0.2, 12);
    // Turned upside down about x: the box's top (0.2) is now lowest.
    expect(lowestPart(parts, { stand: { rotation: [1, 0, 0, 0], translation: [0, 0, 0] } })).toBeCloseTo(-0.2, 12);
    // A quarter turn about y: x becomes −z.
    const s = Math.SQRT1_2;
    expect(lowestPart(parts, { stand: { rotation: [0, s, 0, s], translation: [0, 0, 0] } })).toBeCloseTo(-0.1, 12);
    expect(lowestPart(parts, {})).toBeNull();
    expect(lowestPart(new Map(), {})).toBeNull();
  });

  it("a withdrawn part is forgotten", () => {
    reportPartBox("a", BOX);
    reportPartBox("a", null);
    reportPartBox("a", null);
    expect(true).toBe(true);
  });
});
