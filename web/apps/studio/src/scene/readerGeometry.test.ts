import type { TargetSpec } from "@etendue/wasm";
import { ShapeUtils } from "three";
import { describe, expect, it } from "vitest";

import { EINK_DEVICES } from "./einkDevices";
import { readerLayout, roundedRect } from "./readerGeometry";
import { flangeInTarget } from "./TargetSurface";

const mm = 1e-3;
const LITE = EINK_DEVICES.pocketbook_inkpad_lite;
const PATTERN = { cx: 0, cy: 0, w: 0.13, h: 0.19 };

describe("a reader's drawing", () => {
  it("keeps the maker's sizes, the display on the pattern under a raised front", () => {
    const L = readerLayout(LITE, PATTERN, null);
    expect(L.body.w).toBeCloseTo(LITE.bodyWidthMm * mm, 12);
    expect(L.body.h).toBeCloseTo(LITE.bodyHeightMm * mm, 12);
    expect(L.front - L.back).toBeCloseTo(LITE.bodyThicknessMm * mm, 12);
    expect(L.front).toBeGreaterThan(0);
    expect([L.window.cx, L.window.cy]).toEqual([PATTERN.cx, PATTERN.cy]);
    // The display sits where the maker puts it in the body.
    expect(L.window.cx - L.body.cx).toBeCloseTo(LITE.activeOffsetMm[0] * mm, 12);
    expect(L.window.w).toBeGreaterThan(LITE.activeWidthMm * mm);
    expect(L.window.w).toBeLessThan(L.body.w);
    expect(L.holder).toBeNull();
  });

  it("puts the InkPad Lite's buttons in its wide margin, beside the display, and a chin bar under it", () => {
    const L = readerLayout(LITE, PATTERN, null);
    expect(L.buttons).toHaveLength(4);
    for (const b of L.buttons) {
      expect(b.cx - b.w / 2).toBeGreaterThan(L.window.cx + L.window.w / 2);
      expect(b.cx + b.w / 2).toBeLessThan(L.body.cx + L.body.w / 2);
    }
    const chin = readerLayout(EINK_DEVICES.pocketbook_inkpad4, { cx: 0, cy: 0, w: 0.11, h: 0.15 }, null);
    for (const b of chin.buttons) {
      expect(b.cy + b.h / 2).toBeLessThan(chin.window.cy - chin.window.h / 2);
      expect(b.cy - b.h / 2).toBeGreaterThan(chin.body.cy - chin.body.h / 2);
    }
  });

  it("is held on the flange: clamp, plate and adapter fill the gap to it", () => {
    const L = readerLayout(LITE, PATTERN, [0, 0, -0.025]);
    const h = L.holder!;
    expect(h.flange.to).toBeCloseTo(-0.025, 12);
    expect(h.flange.from).toBeCloseTo(L.back - h.clamp.thickness - h.plate.thickness, 12);
    expect(h.flange.from).toBeGreaterThan(h.flange.to);
    // A flange in front of the body's back holds nothing.
    expect(readerLayout(LITE, PATTERN, [0, 0, 0.01]).holder).toBeNull();
  });

  it("finds the flange behind a target hung on a robot's link", () => {
    const target = {
      id: "t",
      parent: "fr5/tool0",
      parent_se3_self: { rotation: [0, 0, 0, 1], translation: [0.01, 0, 0.025] },
    } as unknown as TargetSpec;
    const f = flangeInTarget(target)!;
    expect(f[0]).toBeCloseTo(-0.01, 12);
    expect(f[2]).toBeCloseTo(-0.025, 12);
    expect(flangeInTarget({ ...target, parent: "world" })).toBeNull();
  });

  it("a rounded rectangle spans its size, corners cut by the radius", () => {
    const pts = roundedRect({ cx: 1, cy: 2, w: 0.4, h: 0.2 }, 0.05).getPoints(8);
    const xs = pts.map((p) => p.x);
    const ys = pts.map((p) => p.y);
    expect(Math.min(...xs)).toBeCloseTo(0.8, 12);
    expect(Math.max(...ys)).toBeCloseTo(2.1, 12);
    const area = Math.abs(ShapeUtils.area(pts));
    expect(area).toBeCloseTo(0.4 * 0.2 - (4 - Math.PI) * 0.05 ** 2, 3);
  });
});
