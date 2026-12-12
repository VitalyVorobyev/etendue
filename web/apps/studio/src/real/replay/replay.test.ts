/**
 * A replay's results as the studio shows them (P24e): the e2e suite's report fixture is a
 * `replay_report.json` the Rust type reads (its schema), the image view's marks, and the words of
 * a replay in flight.
 */

import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";

import { describe, expect, it } from "vitest";

import type { ReplayImage, ReplayReport } from "../../kernel/replay";
import { type ReplayRunning, clock, replayFraction, replayLabel } from "../../state/replayRun";
import { imageMarks, imageStats, residualRms } from "./marks";
import { schemaErrors } from "./schemaCheck";

const ROOT = resolve(process.cwd(), "../../..");
const json = (path: string) => JSON.parse(readFileSync(join(ROOT, path), "utf8")) as Record<string, unknown>;

describe("the replay report", () => {
  const schema = json("schemas/replay_report.schema.json");
  const fixture = json("web/apps/studio/e2e/fixtures/replay_report_demo_rig.json") as unknown as ReplayReport;

  it("of the e2e suite is one the CLI could write", () => {
    expect(schemaErrors(schema, fixture)).toEqual([]);
    // Failed: no calibration, its error instead.
    const { calibration: _, ...failed } = fixture;
    expect(schemaErrors(schema, { ...failed, calibration_error: "no camera fits" })).toEqual([]);
    expect(schemaErrors(schema, { ...fixture, extra: 1 })).toContain("/extra: not allowed");
  });
});

const image: ReplayImage = {
  camera: "cam0",
  capture: "0000",
  image: "dataset/images/cam0/0000.png",
  size: [64, 48],
  truth: [
    [10, 10],
    [20, 10],
    [30, 10],
  ],
  detected: [
    { pixel: [10.1, 10], projected: [10, 10] },
    { pixel: [20, 10.2], projected: [20, 10] },
    { pixel: [30, 10] },
  ],
};

describe("the image view", () => {
  it("counts what an image shows", () => {
    const s = imageStats(image);
    expect(s).toMatchObject({ expected: 3, detected: 3, residuals: 2 });
    expect(s.rms).toBeCloseTo(Math.sqrt((0.01 + 0.04) / 2), 12);
    expect(residualRms([])).toBe(0);
  });

  it("draws the truth, the residuals and the features the calibration did not use", () => {
    const all = imageMarks(image, { truth: true, detected: true }, 10, 0.2);
    const crosses = all.filter((m) => m.kind === "point" && m.cross);
    // Three true points (signal) and two projections (muted).
    expect(crosses.filter((m) => m.kind === "point" && m.tone === "signal")).toHaveLength(3);
    expect(crosses.filter((m) => m.kind === "point" && m.tone === "muted")).toHaveLength(2);
    // The unused feature, a plain warn dot.
    expect(all).toContainEqual({ kind: "point", x: 30, y: 10, radius: 2.5, tone: "warn" });
    // Residuals magnified ten times from the observed point.
    const segments = all.filter((m) => m.kind === "segments").flatMap((m) => (m.kind === "segments" ? m.points : []));
    expect(segments.slice(0, 4)).toEqual([10.1, 10, 10.1 + 10 * (10 - 10.1), 10]);
    expect(imageMarks(image, { truth: false, detected: false }, 10, 0.2)).toEqual([]);
  });
});

describe("a replay in flight", () => {
  const running: ReplayRunning = {
    id: "r",
    name: "table",
    dataset: "/data/real/demo_rig",
    startedAt: 0,
    progress: null,
    calibrating: null,
    log: [],
  };

  it("says its stage and image", () => {
    expect(replayLabel(running)).toBe("Building the cell and its ground truth…");
    const rendering = { ...running, progress: { stage: "render" as const, done: 3, total: 16 } };
    expect(replayLabel(rendering)).toBe("Rendering: image 3 of 16");
    expect(replayFraction(rendering)).toBe(3 / 16);
    const detecting = { ...running, progress: { stage: "detect" as const, done: 16, total: 16 } };
    expect(replayLabel(detecting)).toBe("Detecting: image 16 of 16");
    expect(replayLabel({ ...detecting, calibrating: "handeye_optimize" })).toBe("Calibrating: handeye_optimize");
  });

  it("tells the time it has taken", () => {
    expect(clock(0)).toBe("0:00");
    expect(clock(61_500)).toBe("1:01");
    expect(clock(3_725_000)).toBe("1:02:05");
  });
});
