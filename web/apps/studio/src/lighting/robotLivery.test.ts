import { describe, expect, it } from "vitest";

import { findBands, findCap, findFlange, liveryRegions, triangles } from "./robotLivery";
import type { Axis, V } from "./urdfAxes";

/**
 * A solid of revolution about the line through `o` along `axis` (unit), with radius `profile[i][1]`
 * at axial position `profile[i][0]`, closed by flat discs at both ends: a robot link's tube.
 */
function lathe(profile: readonly [number, number][], o: V, axis: V, segments = 48): number[] {
  const u: V = Math.abs(axis[2]) < 0.9 ? [0, 0, 1] : [1, 0, 0];
  // Two unit vectors across the axis.
  const cross = (a: V, b: V): V => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
  const e1 = cross(axis, u);
  const n1 = Math.hypot(...e1);
  const x: V = [e1[0] / n1, e1[1] / n1, e1[2] / n1];
  const y = cross(axis, x);
  const at = (s: number, r: number, k: number): V => {
    const a = (2 * Math.PI * k) / segments;
    const c = r * Math.cos(a);
    const d = r * Math.sin(a);
    return [0, 1, 2].map((i) => o[i]! + s * axis[i]! + c * x[i]! + d * y[i]!) as V;
  };
  const out: number[] = [];
  const tri = (a: V, b: V, c: V) => out.push(...a, ...b, ...c);
  for (let i = 0; i + 1 < profile.length; i++) {
    const [s0, r0] = profile[i]!;
    const [s1, r1] = profile[i + 1]!;
    for (let k = 0; k < segments; k++) {
      tri(at(s0, r0, k), at(s1, r1, k), at(s1, r1, k + 1));
      tri(at(s0, r0, k), at(s1, r1, k + 1), at(s0, r0, k + 1));
    }
  }
  for (const [s, r] of [profile[0]!, profile.at(-1)!]) {
    for (let k = 0; k < segments; k++) tri(at(s, 0, 0), at(s, r, k), at(s, r, k + 1));
  }
  return out;
}

const Z: V = [0, 0, 1];
const O: V = [0, 0, 0];

describe("the robot livery's regions", () => {
  it("finds the end cap of a joint housing, at its face and its radius", () => {
    const housing = triangles(
      lathe(
        [
          [-0.06, 0.055],
          [0.06, 0.055],
        ],
        O,
        Z,
      ),
      null,
    );
    const cap = findCap(housing, O, Z);
    expect(cap).not.toBeNull();
    expect(cap!.end).toBeCloseTo(0.06, 9);
    expect(cap!.radius).toBeGreaterThan(0.05);
    expect(cap!.radius).toBeLessThan(0.06);
    // The other end, the other way along the axis.
    expect(findCap(housing, O, [0, 0, -1])!.end).toBeCloseTo(0.06, 9);
  });

  it("finds no cap on an end too small to be one", () => {
    const pin = triangles(
      lathe(
        [
          [0, 0.01],
          [0.1, 0.01],
        ],
        O,
        Z,
      ),
      null,
    );
    expect(findCap(pin, O, Z)).toBeNull();
  });

  it("finds a sleeve band where the tube between two joints meets each housing", () => {
    // A tube along x from a joint at x = 0 to one at x = 0.4, radius 0.05, and housings of 0.07 at each end.
    const tube = lathe(
      [
        [0, 0.07],
        [0.06, 0.07],
        [0.06, 0.05],
        [0.34, 0.05],
        [0.34, 0.07],
        [0.4, 0.07],
      ],
      [0, 0, 0.2],
      [1, 0, 0],
    );
    const a: Axis = { origin: [0, 0, 0], dir: Z };
    const b: Axis = { origin: [0.4, 0, 0], dir: Z };
    const bands = findBands(triangles(tube, null), a, b, 0.02);
    expect(bands).toHaveLength(2);
    const [low, high] = bands;
    expect(low!.from).toBeCloseTo(0.06, 2);
    expect(low!.to - low!.from).toBeCloseTo(0.02, 12);
    expect(high!.to).toBeCloseTo(0.34, 2);
    expect(low!.radius).toBeCloseTo(0.05, 3);
    // Axes not parallel, or too close together: no tube between them.
    expect(findBands(triangles(tube, null), a, { origin: [0.4, 0, 0], dir: [1, 0, 0] }, 0.02)).toEqual([]);
    expect(findBands(triangles(tube, null), a, { origin: [0.1, 0, 0], dir: Z }, 0.02)).toEqual([]);
  });

  it("finds the flange: the mesh's last stretch along the tool axis", () => {
    const wrist = triangles(
      lathe(
        [
          [0, 0.045],
          [0.08, 0.045],
          [0.08, 0.04],
          [0.1, 0.04],
        ],
        O,
        Z,
      ),
      null,
    );
    const flange = findFlange(wrist, { origin: O, dir: Z }, 0.018);
    expect(flange!.from).toBeCloseTo(0.082, 9);
    expect(flange!.radius).toBeCloseTo(0.041, 6);
  });

  it("leaves out the base's downward cap and the cap facing the tool", () => {
    const housing = triangles(
      lathe(
        [
          [-0.06, 0.055],
          [0.06, 0.055],
        ],
        O,
        Z,
      ),
      null,
    );
    const layout = { bandWidth: 0.02, flangeLength: 0.018 };
    const axes: Axis[] = [{ origin: O, dir: Z }];
    expect(liveryRegions(housing, axes, null, layout).caps).toHaveLength(2);
    expect(liveryRegions(housing, axes, null, layout, true).caps).toHaveLength(1);
    const withTool = liveryRegions(housing, axes, { origin: O, dir: Z }, layout);
    expect(withTool.caps).toHaveLength(1);
    expect(withTool.flange).not.toBeNull();
  });

  it("reads an indexed mesh through its index", () => {
    const tris = triangles([0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1], [0, 1, 2, 0, 2, 3]);
    expect(tris.count).toBe(2);
    expect(tris.corner(1, 2)).toEqual([0, 0, 1]);
  });
});
