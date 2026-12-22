import { describe, expect, it } from "vitest";

import type { CameraSummary } from "../kernel/native";
import { type Attempt, KEEP, differences, foundOf, freeSlot, nextNumber, withAttempt } from "./attempts";

const attempt = (n: number, slot: number, cell = "a") => ({ n, slot, cell }) as Attempt;
const summary = (camera: string, matched: number, visible: number, rms_px: number) =>
  ({ camera, matched, visible, rms_px }) as CameraSummary;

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

  it("count what was found over the cameras rendered", () => {
    const dataset = { detection: [summary("l", 30, 40, 0.1), summary("r", 10, 40, 0.3), summary("x", 0, 40, 0)] };
    const both = { dataset, cameras: ["l", "r"] } as unknown as Attempt;
    expect(foundOf(both)).toMatchObject({ matched: 40, visible: 80 });
    expect(foundOf(both).rmsPx).toBeCloseTo(Math.sqrt((30 * 0.01 + 10 * 0.09) / 40), 12);
    expect(foundOf(both, "r")).toEqual({ matched: 10, visible: 40, rmsPx: 0.3 });
    expect(foundOf({ dataset, cameras: ["x"] } as unknown as Attempt).rmsPx).toBeNull();
  });

  it("say what changed", () => {
    expect(differences({ light: "4 W", quality: "quick" }, { light: "6 W", quality: "quick" })).toEqual([
      "light 4 W → 6 W",
    ]);
    expect(differences({ a: "1", b: "2" }, { a: "1", c: "3" })).toEqual(["c none → 3", "b 2 → none"]);
  });
});
