import type { EnclosureSpec } from "@etendue/wasm";
import { describe, expect, it } from "vitest";

import { PROFILE, frameMembers } from "./EnclosureFrame";

const BOX = {
  id: "cell",
  parent: "world",
  parent_se3_self: { rotation: [0, 0, 0, 1], translation: [0, 0, 0] },
  size_m: [1, 0.8, 0.9],
  reflectance: 0.9,
} as EnclosureSpec;

describe("an enclosure's frame", () => {
  it("has a profile on every edge of a closed box, outside its walls, within its height", () => {
    const members = frameMembers(BOX);
    expect(members).toHaveLength(12);
    // Outside the walls' planes along both axes it is not on, at the floor or the top.
    const off = members.map(({ axis, centre: [x, y, z] }) => [
      axis === 0 ? 0 : Math.abs(Math.abs(x) - (0.5 + PROFILE / 2)),
      axis === 1 ? 0 : Math.abs(Math.abs(y) - (0.4 + PROFILE / 2)),
      axis === 2 ? 0 : Math.min(Math.abs(z - PROFILE / 2), Math.abs(z - (0.9 - PROFILE / 2))),
    ]);
    expect(Math.max(...off.flat())).toBeLessThan(1e-12);
    expect(members.filter((m) => m.axis === 2).every((m) => m.length === 0.9)).toBe(true);
  });

  it("leaves out an edge between two open faces", () => {
    const open = { type: "open" } as const;
    const members = frameMembers({ ...BOX, faces: { ceiling: open, x_max: open } });
    // The x_max wall's top edge meets two open faces; the other edges keep a wall.
    expect(members).toHaveLength(11);
    expect(members.some((m) => m.axis === 1 && m.centre[0] > 0 && m.centre[2] > 0.5)).toBe(false);
  });
});
