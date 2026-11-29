import { describe, expect, it } from "vitest";

import type { ResidualMap, TwinReport, ViewVersus } from "../kernel/real";
import { arrows, longest, offBand, paramRows, viewSeries } from "./compare";

const stat = (rms: number) => ({ points: 10, mean_px: rms, rms_axis_px: rms, max_px: 2 * rms });

describe("the twin report's tables", () => {
  it("joins each estimate with its twin, and leaves the parameters the twin holds alone", () => {
    const report = {
      estimate: [
        { label: "cam0 fx", unit: "px", value: 2000, sigma: 0.5 },
        { label: "cam0 k3", unit: "", value: 0, sigma: null },
        { label: "hand-eye tx", unit: "mm", value: null, sigma: 0.6 },
      ],
      versus: {
        cameras: [],
        params: [
          {
            label: "cam0 fx",
            unit: "px",
            real: 2000,
            real_sigma: 0.5,
            twin_sigma: 0.25,
            twin_std: 0.3,
            distance_sigma: 1,
          },
          {
            label: "hand-eye tx",
            unit: "mm",
            real: 0,
            real_sigma: 0.6,
            twin_sigma: 0.3,
            twin_std: 0.3,
            distance_sigma: 0,
          },
        ],
      },
    } as unknown as TwinReport;
    const rows = paramRows(report);
    expect(rows.map((r) => r.label)).toEqual(["cam0 fx", "cam0 k3", "hand-eye tx"]);
    expect(rows[0]).toMatchObject({ value: 2000, sigmaRatio: 2, stdRatio: 1.2 });
    expect(rows[0]!.stdRatio).toBeCloseTo(1.2, 12);
    expect(rows[1]).toMatchObject({ twin: null, sigma: null, sigmaRatio: null, stdRatio: null });
    expect(rows[2]).toMatchObject({ value: null, sigmaRatio: 2, stdRatio: 1 });
  });

  it("draws each view of a camera, a gap where one side has none", () => {
    const views: ViewVersus[] = [
      { view: 0, camera: "a", real: stat(0.1), twin: stat(0.12) },
      { view: 0, camera: "b", real: stat(0.3), twin: stat(0.3) },
      { view: 1, camera: "a", real: stat(0.2), twin: null },
    ];
    const [real, twin] = viewSeries(views, "a");
    expect(real!.points).toEqual([
      { x: 0, y: 0.1 },
      { x: 1, y: 0.2 },
    ]);
    expect(twin!.points[0]).toEqual({ x: 0, y: 0.12 });
    expect(Number.isNaN(twin!.points[1]!.y)).toBe(true);
  });

  it("places each bin's arrow at its centre and scales by the longest", () => {
    const bin = (points: number, du: number, dv: number) => ({ points, du_px: du, dv_px: dv });
    const map: ResidualMap = {
      camera: "a",
      size: [800, 600],
      grid: [2, 2],
      real: [bin(5, 0.1, 0), bin(0, 0, 0), bin(0, 0, 0), bin(3, 0, -0.3)],
      twin: [bin(5, 0.4, 0.3), bin(0, 0, 0), bin(0, 0, 0), bin(0, 0, 0)],
    };
    expect(arrows(map, "real")).toEqual([
      { x: 200, y: 150, du: 0.1, dv: 0, points: 5 },
      { x: 600, y: 450, du: 0, dv: -0.3, points: 3 },
    ]);
    expect(longest(map)).toBeCloseTo(0.5, 12);
  });

  it("tints a ratio outside the band", () => {
    expect([offBand(1), offBand(1.3), offBand(0.7), offBand(null), offBand(Number.NaN)]).toEqual([
      false,
      true,
      true,
      null,
      null,
    ]);
  });
});
