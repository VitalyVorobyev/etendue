import { expect, test } from "vitest";

import type { CellRequest, Score, Share } from "./predict";
import { limit, sameRequest, weakest } from "./predict";

const share = (id: string, whole: number, found: number): Share => ({ id, whole, found });

test("the weakest capture is one that sees markers", () => {
  expect(weakest([share("a", 0, 0), share("b", 10, 9), share("c", 10, 2)])).toMatchObject({ id: "c", index: 2 });
  expect(weakest([share("a", 0, 0)])).toBeNull();
});

const score = (change: Partial<Score>): Score => ({
  whole: 100,
  found: 60,
  share: 0.6,
  views: 4,
  views_lost: 1,
  noise_px: 0.01,
  white_dn: 100,
  black_dn: 20,
  veil_dn: 0,
  contrast: 0.6,
  blur_px: 2.8,
  saturated: 0,
  mirrored_views: 0,
  veil_step_views: 0,
  veil_step_share: 0,
  light_maps: [],
  radiant_power_w: 10,
  captures: [],
  cameras: [],
  by_view: [],
  outside_validated: [],
  notes: [],
  ...change,
});

test("what limits the detection is named, the light only when it does", () => {
  expect(limit(score({}))).toContain("Not the light");
  expect(limit(score({ saturated: 0.2 }))).toContain("overexposed");
  expect(limit(score({ veil_step_views: 2 }))).toContain("2 of 4 views");
  expect(limit(score({ contrast: 0.1 }))).toContain("little contrast");
  expect(limit(score({ share: 0.98 }))).toBeNull();
});

test("a suggestion holds for the cell whatever its lights are now", () => {
  const scenario = {} as CellRequest["scenario"];
  const cell = (lights: unknown[], description = ""): CellRequest => ({
    scene: { lights, description } as unknown as CellRequest["scene"],
    origin: "/a/scene.json",
    scenario,
    photometric: {},
  });
  expect(sameRequest(cell([1]), cell([2]))).toBe(false);
  expect(sameRequest(cell([1]), cell([2]), true)).toBe(true);
  expect(sameRequest(cell([1]), cell([1], "moved"), true)).toBe(false);
});
