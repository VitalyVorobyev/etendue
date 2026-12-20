import type { BakedSample } from "@etendue/wasm";
import type { Iso3 } from "@vitavision/three";
import { describe, expect, it } from "vitest";

import type { DatasetIndex, ViewMarks } from "../../kernel/renderedDataset";
import { bakedCaptures, detectionMarks, frameAt, nearestCapture, samePose, stepCapture, stripeMarks } from "./frames";
import { exposureText } from "./RenderedBar";

const POSE: Iso3 = { rotation: [0, 0, 0, 1], translation: [0.4, 0, 0.1] };

/** Samples every 0.01 s, captures at 10, 30 and 60. */
const SAMPLES = Array.from({ length: 80 }, (_, k) => ({
  t: k * 0.01,
  capture: k === 10 ? { id: "cap_000" } : k === 30 ? { id: "cap_001" } : k === 60 ? { id: "cap_002" } : null,
})) as unknown as BakedSample[];

function index(patch: Partial<DatasetIndex> = {}): DatasetIndex {
  return {
    output: "/proj/datasets/cell",
    cameras: ["cam0", "cam1"],
    target: "board",
    points: 4,
    views: 6,
    visible: 12,
    inView: [],
    captures: ["cap_000", "cap_001", "cap_002"].map((id, i) => ({
      id,
      sample: [10, 30, 60][i]!,
      t: 0,
      worldSe3Target: { rotation: [0, 0, 0, 1], translation: [0.4, 0, 0.1] },
    })),
    images: [
      { camera: "cam0", target: ["cap_000", "cap_001", "cap_002"], laser: ["cap_001"] },
      { camera: "cam1", target: [], laser: [] },
    ],
    detector: "test",
    detection: [],
    stripeMethod: null,
    photometric: null,
    render: null,
    calibration: [],
    problems: [],
    ...patch,
  };
}

const url = (path: string) => `asset://${path}`;

describe("rendered frames", () => {
  const captures = bakedCaptures(SAMPLES);

  it("finds the bake's captures, the nearest and the next ones", () => {
    expect(captures).toEqual([
      { id: "cap_000", k: 10 },
      { id: "cap_001", k: 30 },
      { id: "cap_002", k: 60 },
    ]);
    expect(nearestCapture(captures, 0)?.id).toBe("cap_000");
    expect(nearestCapture(captures, 20)?.id).toBe("cap_000");
    expect(nearestCapture(captures, 21)?.id).toBe("cap_001");
    expect(nearestCapture(captures, 79)?.id).toBe("cap_002");
    expect(nearestCapture([], 5)).toBeNull();
    expect(stepCapture(captures, 30, 1)?.id).toBe("cap_002");
    expect(stepCapture(captures, 30, -1)?.id).toBe("cap_000");
    expect(stepCapture(captures, 10, -1)).toBeNull();
  });

  it("shows the nearest capture's image, with the playhead's distance from it", () => {
    const f = frameAt(index(), captures, SAMPLES, "cam0", 34, false, () => POSE, url);
    expect(f).toEqual({
      kind: "image",
      capture: "cap_001",
      k: 30,
      dt: expect.closeTo(0.04, 12) as number,
      url: "asset://images/cam0/cap_001.png",
    });
    const laser = frameAt(index(), captures, SAMPLES, "cam0", 30, true, () => POSE, url);
    expect(laser.kind === "image" && laser.url).toBe("asset://images/cam0/cap_001_laser.png");
  });

  it("says why there is no frame: no image, no such capture, another pose", () => {
    const none = (f: ReturnType<typeof frameAt>) => (f.kind === "none" ? f.reason : f.kind);
    expect(none(frameAt(index(), captures, SAMPLES, "cam1", 10, false, () => POSE, url))).toBe(
      "No image of cam1 at cap_000",
    );
    expect(none(frameAt(index(), captures, SAMPLES, "cam0", 10, true, () => POSE, url))).toBe(
      "No laser-frame image of cam0 at cap_000",
    );
    const fewer = index({ captures: index().captures.slice(1) });
    expect(none(frameAt(fewer, captures, SAMPLES, "cam0", 10, false, () => POSE, url))).toBe(
      "The dataset has no cap_000",
    );
    const moved: Iso3 = { rotation: [0, 0, 0, 1], translation: [0.4, 0, 0.1001] };
    expect(none(frameAt(index(), captures, SAMPLES, "cam0", 10, false, () => moved, url))).toMatch(/another pose/);
    expect(samePose(index().captures[0]!, { rotation: [0, 0, 0, -1], translation: [0.4, 0, 0.1] })).toBe(true);
    expect(samePose(index().captures[0]!, undefined)).toBe(false);
  });

  it("draws residuals magnified, misses as rings, strays in the defect tone", () => {
    const view: ViewMarks = {
      camera: "cam0",
      truth: [
        { point: 0, pixel: [10, 10] },
        { point: 1, pixel: [20, 10] },
      ],
      blocked: 0,
      detected: [
        { point: 0, pixel: [10.5, 10] },
        { point: 7, pixel: [40, 40] },
      ],
      status: "ok",
      reason: null,
      check: { matched: 1, mislabelled: 0, unmatched: 1, rms_px: 0.5, max_px: 0.5 },
      stripeTruth: [[1, 2]],
      stripe: [
        [1, 2.1],
        [2, 2.2],
      ],
      stripeCheck: null,
    };
    const { marks, stats } = detectionMarks(view, 10);
    expect(stats).toEqual({ found: 2, expected: 2, missed: 1, stray: 1, rmsPx: 0.5 });
    expect(marks).toContainEqual({ kind: "segment", x1: 10, y1: 10, x2: 15, y2: 10, tone: "warn" });
    expect(marks).toContainEqual({ kind: "circle", cx: 20, cy: 10, r: 5, tone: "defect" });
    expect(marks).toContainEqual({ kind: "point", x: 40, y: 40, radius: 3, tone: "defect" });
    expect(stripeMarks(view)).toHaveLength(3);
  });

  it("states the exposure from the photometric report", () => {
    expect(exposureText(null, false)).toBe("not a photometric render");
    const report = {
      wavelength_nm: 405,
      lens_transmission: 0.85,
      exposure: { type: "fixed" as const, exposure_s: 0.02 },
      laser_frame: { exposure_s: 9e-5, gain: 4 },
      cameras: [{ camera: "cam0", exposure: { exposure_s: 0.02 }, gain_dn_per_electron: 0.00775568, bits: 8 }],
    };
    expect(exposureText(report, false)).toBe("exposure 20.0 ms · 0.00776 DN/e⁻ · 8 bit");
    expect(exposureText(report, true)).toBe("exposure 90 µs · gain ×4");
  });
});
