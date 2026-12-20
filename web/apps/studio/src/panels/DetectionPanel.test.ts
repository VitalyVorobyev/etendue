import { describe, expect, it } from "vitest";

import type { CameraSummary } from "../kernel/native";
import type { DatasetIndex } from "../kernel/renderedDataset";
import type { Dataset } from "../kernel/native";
import { centresOf, detectorName, inView, pooled, reprojection } from "./DetectionPanel";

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
    expect(pooled([camera({ visible: 5 })])).toEqual({ matched: 0, visible: 5, bias: 0, scatter: 0, rms: 0, p95: 0 });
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

describe("inView", () => {
  const rows = [camera({ camera: "a", matched: 10, visible: 30 }), camera({ camera: "b", matched: 5, visible: 30 })];
  const index = (output: string) => ({ output, inView: [{ camera: "a", points: 12 }] }) as unknown as DatasetIndex;

  it("counts the markers in view, not every marker that projects", () => {
    const [a, b] = inView(rows, index("/d"), "/d");
    expect(a!.visible).toBe(12);
    // A camera the index does not know keeps the detector's count.
    expect(b!.visible).toBe(30);
  });

  it("never expects fewer than were matched", () => {
    expect(inView([camera({ camera: "a", matched: 20, visible: 30 })], index("/d"), "/d")[0]!.visible).toBe(20);
  });

  it("leaves the rows of a dataset the index is not of", () => {
    expect(inView(rows, index("/other"), "/d")).toBe(rows);
    expect(inView(rows, null, "/d")).toBe(rows);
  });
});

describe("reprojection", () => {
  it("pools the cameras' RMS by their points", () => {
    const r = reprojection([
      { camera: "a", rmsPx: 0.1, points: 100 },
      { camera: "b", rmsPx: 0.3, points: 300 },
    ]);
    expect(r).toBeCloseTo(Math.sqrt((0.01 * 100 + 0.09 * 300) / 400), 12);
  });

  it("is null without a calibration", () => {
    expect(reprojection([])).toBeNull();
  });
});

describe("centresOf", () => {
  const found = { detector: "d", detection: [camera({})] };
  const dataset = (detector: string | null, detection = found.detection) =>
    ({ detector, detection }) as unknown as Dataset;

  it("is the detection the dataset shows", () => {
    expect(centresOf(dataset("calibration-rs 1.5.0"), { ellipse: null, photometric: found })).toBe("photometric");
    expect(centresOf(dataset("calibration-rs 1.5.0"), { ellipse: found, photometric: null })).toBe("ellipse");
  });

  it("else reads the description", () => {
    const none = { ellipse: null, photometric: null };
    expect(centresOf(dataset("calibration-rs (ring grid, photometric centres)"), none)).toBe("photometric");
    expect(centresOf(dataset("calibration-rs (ring grid, ellipse centres)"), none)).toBe("ellipse");
    expect(centresOf(dataset("calib-targets"), none)).toBeNull();
  });
});
