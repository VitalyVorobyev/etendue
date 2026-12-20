import type { EnclosureSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { patchMeshes, wallFaces } from "./enclosure";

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

describe("patchMeshes", () => {
  it("cuts each face into the solve's patches, wound into the cell, at their radiance", () => {
    const e = cell({ y_max: { type: "open" } });
    const faces = (["x_min", "x_max", "y_min", "y_max", "floor", "ceiling"] as const).map((face, i) => ({
      face,
      divisions: [2, 3] as [number, number],
      radiance: [1, 2, 3, 4, 5, 6].map((l) => l + 10 * i),
    }));
    const meshes = patchMeshes(e, { enclosure: "cell", size_m: e.size_m, faces });
    expect(meshes.map((m) => m.name)).toEqual(["x_min", "x_max", "y_min", "floor", "ceiling"]);
    const centre = [0, 0, 0.3];
    for (const m of meshes) {
      expect(m.positions.length).toBe(2 * 3 * 6 * 3);
      expect(m.radiance.length).toBe(2 * 3 * 6);
      // Every triangle faces the cell's centre.
      for (let t = 0; t < m.positions.length / 9; t++) {
        const p = (j: number) => [0, 1, 2].map((c) => m.positions[9 * t + 3 * j + c]!);
        const [a, b, c] = [p(0), p(1), p(2)];
        const ab = b.map((x, i) => x - a[i]!);
        const ac = c.map((x, i) => x - a[i]!);
        const n = [
          ab[1]! * ac[2]! - ab[2]! * ac[1]!,
          ab[2]! * ac[0]! - ab[0]! * ac[2]!,
          ab[0]! * ac[1]! - ab[1]! * ac[0]!,
        ];
        const toCentre = centre.map((x, i) => x - a[i]!);
        expect(n[0]! * toCentre[0]! + n[1]! * toCentre[1]! + n[2]! * toCentre[2]!).toBeGreaterThan(0);
      }
    }
    // The floor's first patch is at its −x, −y corner, its last at +x, +y; radiance row by row.
    const floor = meshes.find((m) => m.name === "floor")!;
    expect(floor.positions[0]).toBeCloseTo(-0.5, 6);
    expect(floor.positions[1]).toBeCloseTo(-0.4, 6);
    expect(floor.positions[2]).toBe(0);
    expect(floor.radiance[0]).toBe(41);
    expect(floor.radiance[floor.radiance.length - 1]).toBe(46);
  });
});
