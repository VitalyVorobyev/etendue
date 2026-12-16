import { describe, expect, it } from "vitest";

import { flatten } from "./printMesh";

describe("printed mesh", () => {
  it("is flattened as the kernel lays out its own", () => {
    const flat = flatten({
      positions: [
        [0, 0, 0],
        [1, 0, 0],
        [0, 1, 0],
      ],
      normals: [
        [0, 0, 1],
        [0, 0, 1],
        [0, 0, 1],
      ],
      triangles: [[0, 1, 2]],
      dark: [true],
    });
    expect(Array.from(flat.positions)).toEqual([0, 0, 0, 1, 0, 0, 0, 1, 0]);
    expect(Array.from(flat.indices)).toEqual([0, 1, 2]);
    expect(flat.dark).toEqual([true]);
  });
});
