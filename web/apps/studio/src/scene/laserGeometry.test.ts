import { describe, expect, it } from "vitest";

import {
  type Frame,
  type Laser,
  type PlanarTarget,
  clipToSquare,
  fanReach,
  frameOf,
  frameOfPose,
  hexagonMetrics,
  planeLine,
  stripeOnTarget,
  toFrameXY,
} from "./laserGeometry";

/** A laser at the origin looking down −Z, its sheet in the world's x = 0 plane… rotated by `yaw`. */
function laserAt(origin: [number, number, number], yaw = 0, halfAngle = 0.4, length = 1): Laser {
  const [c, s] = [Math.cos(yaw), Math.sin(yaw)];
  return {
    frame: { origin, x: [c, s, 0], y: [-s, c, 0], z: [0, 0, -1] },
    halfAngle,
    length,
  };
}

/** A target facing +Z (up) at height `z`. */
function targetAt(z: number, half = 0.1): PlanarTarget {
  return { frame: { origin: [0, 0, z], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] }, halfWidth: half, halfHeight: half };
}

describe("fan reach", () => {
  it("rays stop on the target, else on its plane, else on the table, within the working range", () => {
    const laser = laserAt([0, 0, 0.5], 0, 0.6, 2);
    const rays = fanReach(laser, [targetAt(0.2)], 0, 8);
    const central = rays[4]!;
    expect(central.phi).toBeCloseTo(0, 12);
    expect(central.reach).toBeCloseTo(0.3, 12);
    expect(central.onTarget).toBe(true);
    // The outermost rays pass the 0.2 m-wide target and end on its plane, 0.3 m down.
    const edge = rays[0]!;
    expect(edge.onTarget).toBe(false);
    expect(edge.reach).toBeCloseTo(0.3 / Math.cos(0.6), 12);
    // A target facing away along the fan (its plane parallel to the rays): the working range.
    const side: PlanarTarget = {
      frame: { origin: [0.3, 0, 0.2], x: [0, 1, 0], y: [0, 0, 1], z: [1, 0, 0] },
      halfWidth: 0.1,
      halfHeight: 0.1,
    };
    const range = 1.15 * Math.hypot(0.3, 0.3);
    expect(fanReach(laser, [side], null, 2)[1]!.reach).toBeCloseTo(range, 12);
    // Without a target or a table, the length; with only a table, the table.
    expect(fanReach(laser, [], null, 2)[0]!.reach).toBe(2);
    expect(fanReach(laser, [], 0, 2)[1]!.reach).toBeCloseTo(0.5, 12);
  });
});

describe("stripe on a target", () => {
  it("is the plane's line across the target, inside the extent", () => {
    const stripe = stripeOnTarget(laserAt([0.02, 0, 0.5], 0, 1.2, 2), targetAt(0.2))!;
    expect(stripe).not.toBeNull();
    for (const p of stripe) {
      expect(p[0]).toBeCloseTo(0.02, 12);
      expect(p[2]).toBeCloseTo(0.2, 12);
    }
    expect(Math.abs(stripe[1][1] - stripe[0][1])).toBeCloseTo(0.2, 12);
  });

  it("is cut by the fan's opening and its length", () => {
    // 0.3 m to the target; a half-angle of 0.1 rad spans ±0.3·tan(0.1).
    const narrow = stripeOnTarget(laserAt([0, 0, 0.5], 0, 0.1, 2), targetAt(0.2))!;
    expect(Math.abs(narrow[1][1] - narrow[0][1])).toBeCloseTo(2 * 0.3 * Math.tan(0.1), 9);
    // Too short to reach.
    expect(stripeOnTarget(laserAt([0, 0, 0.5], 0, 0.4, 0.25), targetAt(0.2))).toBeNull();
    // Missing the target.
    expect(stripeOnTarget(laserAt([0.5, 0, 0.5]), targetAt(0.2))).toBeNull();
  });
});

describe("the laser hexagon", () => {
  it("six inward-tilted planes cut a regular hexagon in a plane normal to the axis", () => {
    const rig: Frame = { origin: [0, 0, 0], x: [1, 0, 0], y: [0, 1, 0], z: [0, 0, 1] };
    const lines = Array.from({ length: 6 }, (_, i) => {
      const a = (2 * Math.PI * i) / 6;
      const radial: [number, number, number] = [Math.cos(a), Math.sin(a), 0];
      const tilt = 0.15;
      // Plane normal: radial, tilted toward the axis; origin on a 30 mm circle.
      const n: [number, number, number] = [radial[0] * Math.cos(tilt), radial[1] * Math.cos(tilt), Math.sin(tilt)];
      const laser: Laser = {
        frame: { origin: [0.03 * radial[0], 0.03 * radial[1], 0], x: n, y: [-radial[1], radial[0], 0], z: [0, 0, 1] },
        halfAngle: 0.5,
        length: 1,
      };
      const line = planeLine(laser, [0, 0, 0.1], [0, 0, 1])!;
      return toFrameXY(rig, line.point, line.dir);
    });
    const m = hexagonMetrics(lines);
    expect(m.spread).toBeLessThan(1e-9);
    expect(m.mean).toBeCloseTo(0.03 - 0.1 * Math.tan(0.15), 9);
  });

  it("a frame is read from a three.js matrix's columns", () => {
    const f = frameOf([0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 1, 2, 3, 1]);
    expect(f.origin).toEqual([1, 2, 3]);
    expect(f.x).toEqual([0, 1, 0]);
    expect(f.y).toEqual([-1, 0, 0]);
  });
});

describe("frames and clipping", () => {
  it("a pose's frame is its rotated axes", () => {
    // A quarter turn about Z: x → y.
    const s = Math.SQRT1_2;
    const f = frameOfPose({ rotation: [0, 0, s, s], translation: [1, 2, 3] });
    expect(f.x[0]).toBeCloseTo(0, 12);
    expect(f.x[1]).toBeCloseTo(1, 12);
    expect(f.y[0]).toBeCloseTo(-1, 12);
    expect(f.z[2]).toBeCloseTo(1, 12);
    expect(f.origin).toEqual([1, 2, 3]);
  });

  it("a line is cut to a square, or misses it", () => {
    const seg = clipToSquare({ point: [0, 0.5], dir: [1, 0] }, 1)!;
    expect(seg[0]).toEqual([-1, 0.5]);
    expect(seg[1]).toEqual([1, 0.5]);
    expect(clipToSquare({ point: [0, 2], dir: [1, 0] }, 1)).toBeNull();
  });
});
