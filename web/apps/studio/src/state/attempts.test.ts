import { describe, expect, it } from "vitest";

import type { CaptureMarks } from "../kernel/renderedDataset";
import { type Attempt, KEEP, differences, foundIn, foundOf, freeSlot, nextNumber, withAttempt } from "./attempts";

const attempt = (n: number, slot: number, cell = "a") => ({ n, slot, cell }) as Attempt;

describe("attempts", () => {
  it("keep the newest, of one cell", () => {
    let kept: Attempt[] = [];
    for (let i = 0; i < KEEP + 3; i++) {
      const n = nextNumber(kept, "a");
      const slot = freeSlot(kept, "a");
      const next = withAttempt(kept, attempt(n, slot));
      // No attempt that stays shares the new one's folder.
      expect(next.filter((a) => a.slot === slot)).toHaveLength(1);
      kept = next;
    }
    expect(kept.map((a) => a.n)).toEqual(Array.from({ length: KEEP }, (_, i) => i + 4));
    expect(Math.max(...kept.map((a) => a.slot))).toBeLessThan(KEEP);
    expect(withAttempt(kept, attempt(1, 0, "b"))).toHaveLength(1);
    expect(nextNumber(kept, "b")).toBe(1);
  });

  it("a folder shown by several detections is free only once all of them are gone", () => {
    const kept = [attempt(1, 0), attempt(2, 0), attempt(3, 1)];
    expect(freeSlot(kept, "a")).toBe(2);
    expect(freeSlot(kept, "b")).toBe(0);
  });

  it("count what was found of what each image shows", () => {
    const view = (camera: string, truth: number, detected: number[], rms_px: number) => ({
      camera,
      truth: Array.from({ length: truth }, (_, point) => ({ point, pixel: [0, 0] })),
      detected: detected.map((point) => ({ point, pixel: [0, 0] })),
      check: { rms_px },
    });
    const marks = {
      views: [view("l", 4, [0, 1, 2], 0.1), view("r", 4, [3, 9], 0.3), view("x", 4, [], 0)],
    } as unknown as CaptureMarks;
    const found = foundIn(marks, ["l", "r"]);
    // Point 9 is not in view: detected, but no match.
    expect(found).toEqual({ l: { matched: 3, inView: 4, rmsPx: 0.1 }, r: { matched: 1, inView: 4, rmsPx: 0.3 } });
    expect(foundOf({ found })).toMatchObject({ matched: 4, inView: 8 });
    expect(foundOf({ found }).rmsPx).toBeCloseTo(Math.sqrt((3 * 0.01 + 0.09) / 4), 12);
    expect(foundOf({ found }, "r")).toEqual({ matched: 1, inView: 4, rmsPx: 0.3 });
    expect(foundIn(marks, []).x!.rmsPx).toBeNull();
    expect(foundIn(null, [])).toEqual({});
  });

  it("say what changed", () => {
    expect(differences({ light: "4 W", quality: "quick" }, { light: "6 W", quality: "quick" })).toEqual([
      "light 4 W → 6 W",
    ]);
    expect(differences({ a: "1", b: "2" }, { a: "1", c: "3" })).toEqual(["c none → 3", "b 2 → none"]);
  });
});
