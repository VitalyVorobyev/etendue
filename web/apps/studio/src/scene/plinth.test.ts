import { describe, expect, it } from "vitest";

import { PLINTH_HEIGHT, PLINTH_MARGIN, PLINTH_MIN_SIDE, WELL_BELOW, groundOf } from "./plinth";

const EMPTY = { bases: [], enclosures: [], rigs: [], lights: [], parts: [] };

describe("the view's ground", () => {
  it("puts a cell standing on its mounting plane on a plinth, the floor a plinth's height below", () => {
    const g = groundOf({ ...EMPTY, bases: [[0, 0, 0]], rigs: [{ at: [0.5, 0, 0], radius: 0.15 }] });
    expect(g.floor).toBeCloseTo(-PLINTH_HEIGHT, 12);
    expect(g.plinth!.top).toBe(0);
    // Its top covers the robot's base and the rig, with a margin.
    expect(g.plinth!.max[0]).toBeCloseTo(0.65 + PLINTH_MARGIN, 12);
    expect(g.plinth!.min[0]).toBeCloseTo(-0.12 - PLINTH_MARGIN, 12);
    // The rig reaches through an opening.
    expect(g.plinth!.holes).toEqual([{ x: 0.5, y: 0, r: 0.15 }]);
  });

  it("puts the floor at the feet of a cell whose parts reach well below the mounting plane", () => {
    const g = groundOf({
      ...EMPTY,
      bases: [[0, 0, 0]],
      parts: [
        [0, 0, -0.9],
        [0.5, 0, 0.1],
      ],
    });
    expect(g).toEqual({ floor: -0.9, plinth: null });
  });

  it("keeps the plinth for parts reaching only a little below the plane", () => {
    const g = groundOf({ ...EMPTY, bases: [[0, 0, 0]], parts: [[0, 0, -WELL_BELOW / 2]] });
    expect(g.plinth).not.toBeNull();
  });

  it("stands on the lowest of the robot bases and the enclosures' floors", () => {
    const g = groundOf({
      ...EMPTY,
      bases: [[0, 0, 0.1]],
      enclosures: [{ z: 0, min: [-0.5, -0.5], max: [0.5, 0.5] }],
    });
    expect(g.plinth!.top).toBe(0);
    expect(g.plinth!.min).toEqual([-0.5 - PLINTH_MARGIN, -0.5 - PLINTH_MARGIN]);
  });

  it("is never narrower than its least side, and lights high above do not widen it", () => {
    const g = groundOf({ ...EMPTY, bases: [[0, 0, 0]], lights: [{ at: [3, 0, 1.5], radius: 0.2 }] });
    expect(g.plinth!.max[0] - g.plinth!.min[0]).toBeCloseTo(PLINTH_MIN_SIDE, 12);
    expect(g.plinth!.max[1] - g.plinth!.min[1]).toBeCloseTo(PLINTH_MIN_SIDE, 12);
  });

  it("without a robot or an enclosure, stands on the lowest part, or at zero", () => {
    expect(groundOf(EMPTY)).toEqual({ floor: 0, plinth: null });
    expect(groundOf({ ...EMPTY, parts: [[0, 0, -0.2]] })).toEqual({ floor: -0.2, plinth: null });
  });
});
