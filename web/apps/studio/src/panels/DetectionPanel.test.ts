import { describe, expect, it } from "vitest";

import type { CameraSummary } from "../kernel/native";
import { detectorName, pooled } from "./DetectionPanel";

function camera(patch: Partial<CameraSummary>): CameraSummary {
  return {
    camera: "cam",
    views: 1,
    ok: 1,
    no_board: 0,
    partial: 0,
    ambiguous: 0,
    undecoded: 0,
    points: 0,
    visible: 0,
    matched: 0,
    mislabelled: 0,
    unmatched: 0,
    off_board: 0,
    bias_x_px: 0,
    bias_y_px: 0,
    bias_px: 0,
    std_px: 0,
    median_px: 0,
    p95_px: 0,
    rms_px: 0,
    max_px: 0,
    ...patch,
  };
}

describe("pooled", () => {
  it("weights cameras by their matched points", () => {
    // Opposite offsets of 0.3 px on 10 and 30 points: the mean is 0.15 px, and all of the
    // 0.3 px RMS that is not the mean is scatter.
    const p = pooled([
      camera({ matched: 10, visible: 12, bias_x_px: 0.3, rms_px: 0.3 }),
      camera({ matched: 30, visible: 30, bias_x_px: -0.3, rms_px: 0.3 }),
    ]);
    expect(p.matched).toBe(40);
    expect(p.visible).toBe(42);
    expect(p.bias).toBeCloseTo(0.15, 12);
    expect(p.rms).toBeCloseTo(0.3, 12);
    expect(p.scatter).toBeCloseTo(Math.sqrt(0.09 - 0.0225), 12);
  });

  it("is zero without a matched point", () => {
    expect(pooled([camera({ visible: 5 })])).toEqual({ matched: 0, visible: 5, bias: 0, scatter: 0, rms: 0 });
  });
});

describe("detectorName", () => {
  it("keeps the detector and its release, not the details", () => {
    expect(
      detectorName(
        "vision-calibration-detect 1.5.0 (the dataset runner's detector), [detector] {}, matched by marker id",
      ),
    ).toBe("vision-calibration-detect 1.5.0");
    expect(detectorName("calib-targets 0.18.0 marker board detector, corners chess, matched by grid label")).toBe(
      "calib-targets 0.18.0 marker board detector",
    );
    expect(detectorName("calibration-rs 1.4.0")).toBe("calibration-rs 1.4.0");
  });
});
