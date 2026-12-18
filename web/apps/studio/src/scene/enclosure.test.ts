import type { EnclosureSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { wallFaces } from "./enclosure";

const cell = (faces?: EnclosureSpec["faces"]): EnclosureSpec => ({
  id: "cell",
  parent: "world",
  parent_se3_self: { rotation: [0, 0, 0, 1], translation: [0, 0, 0] },
  size_m: [1, 0.8, 0.6],
  reflectance: 0.9,
  ...(faces ? { faces } : {}),
});

describe("wallFaces", () => {
  it("gives six inward-facing faces for a closed box", () => {
    const faces = wallFaces(cell());
    expect(faces).toHaveLength(6);
    for (const f of faces) {
      const toCentre = f.centre.map((c, i) => (i === 2 ? 0.3 : 0) - c);
      const dot = f.normal[0] * toCentre[0]! + f.normal[1] * toCentre[1]! + f.normal[2] * toCentre[2]!;
      expect(dot).toBeGreaterThanOrEqual(0);
      expect(f.reflectance).toBe(0.9);
    }
  });

  it("puts the floor at z = 0 and the ceiling at z = size", () => {
    const faces = wallFaces(cell());
    expect(faces.find((f) => f.name === "floor")!.centre).toEqual([0, 0, 0]);
    expect(faces.find((f) => f.name === "ceiling")!.centre).toEqual([0, 0, 0.6]);
    expect(faces.find((f) => f.name === "x_max")!.size).toEqual([0.8, 0.6]);
  });

  it("leaves open faces out and carries an override's reflectance", () => {
    const faces = wallFaces(cell({ ceiling: { type: "open" }, floor: { type: "matte", reflectance: 0.1 } }));
    expect(faces.map((f) => f.name)).not.toContain("ceiling");
    expect(faces).toHaveLength(5);
    expect(faces.find((f) => f.name === "floor")!.reflectance).toBe(0.1);
  });
});

describe("a face's in-plane axes", () => {
  it("span the face: u, then normal × u, with the sizes of the box along them", () => {
    const [sx, sy, sz] = cell().size_m;
    const along = (v: number[]) => Math.abs(v[0]!) * sx + Math.abs(v[1]!) * sy + Math.abs(v[2]!) * sz;
    for (const f of wallFaces(cell())) {
      const [n, u] = [f.normal, f.u];
      const v = [n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]];
      expect(n[0] * u[0] + n[1] * u[1] + n[2] * u[2]).toBe(0);
      expect(f.size).toEqual([along(u), along(v)]);
    }
  });
});
