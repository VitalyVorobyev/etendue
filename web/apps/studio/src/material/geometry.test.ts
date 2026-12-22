import { describe, expect, it } from "vitest";

import { INITIAL, geometryOf, lobeMesh, lobeRadius } from "./geometry";

describe("the material view's geometry", () => {
  it("asks the kernel in radians, with a film only when it is on", () => {
    const g = geometryOf({ ...INITIAL, cameraFilm: { on: true, angle: 90 } });
    expect(g.light_rad).toBeCloseTo(Math.PI / 6, 12);
    expect(g.view_rad).toBeCloseTo(-Math.PI / 6, 12);
    expect(g.light_film).toBeNull();
    expect(g.camera_film).toEqual({ angle_rad: Math.PI / 2, transmittance: 0.8, extinction: 500 });
  });

  it("closes a lobe around the normal", () => {
    const m = lobeMesh([0, 1], [0, 2, 4], [1, 1, 1, 0, 0, 0]);
    expect(m.indices).toHaveLength(18);
    expect(m.positions[2]).toBeCloseTo(lobeRadius(1), 6);
    // No light, no lobe.
    expect(m.positions.slice(9).every((v) => v === 0)).toBe(true);
  });
});
