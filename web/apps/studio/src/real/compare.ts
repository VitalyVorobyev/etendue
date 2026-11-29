/**
 * The twin report (`etendue real twin`'s `twin_report.json`) as the Real workspace's tables and
 * charts read it: each parameter's real estimate beside its twin, each view's residuals real
 * and twin, the residual maps' arrows. Nothing here computes a statistic the report does not
 * hold; it only joins and orders.
 */

import type { Series } from "@vitavision/charts";

import type { Estimated, ParamVersus, ResidualMap, TwinReport, ViewVersus } from "../kernel/real";

/** A ratio this far from 1 (either way) is tinted: real and twin disagree. */
export const RATIO_BAND = { low: 0.8, high: 1.25 } as const;

/** Whether `r` is outside {@link RATIO_BAND}; `null` when it is not a number. */
export function offBand(r: number | null | undefined): boolean | null {
  if (r == null || !Number.isFinite(r)) return null;
  return r < RATIO_BAND.low || r > RATIO_BAND.high;
}

/** One parameter: the real estimate and σ, and its twin's σ and scatter where the trials move it. */
export interface ParamRow {
  label: string;
  unit: string;
  /** The real estimate (`null`: a hand-eye component, an offset in calibration-rs's tangent). */
  value: number | null;
  /** calibration-rs's σ of the real estimate (`null`: held fixed). */
  sigma: number | null;
  /** The twin, if its trials move the parameter. */
  twin: ParamVersus | null;
  /** Real σ over the twin's σ. */
  sigmaRatio: number | null;
  /** The twin's scatter over its σ. */
  stdRatio: number | null;
}

/** The report's parameters, in its order, each joined with its twin's. */
export function paramRows(report: TwinReport): ParamRow[] {
  const twin = new Map(report.versus.params.map((p) => [p.label, p]));
  return report.estimate.map((e: Estimated) => {
    const t = twin.get(e.label) ?? null;
    const ratio = (a: number | null | undefined, b: number | null | undefined) =>
      a != null && b != null && b !== 0 ? a / b : null;
    return {
      label: e.label,
      unit: e.unit,
      value: e.value ?? null,
      sigma: e.sigma ?? null,
      twin: t,
      sigmaRatio: ratio(e.sigma, t?.twin_sigma),
      stdRatio: ratio(t?.twin_std, t?.twin_sigma),
    };
  });
}

/** Each view's RMS per axis, real and twin, for `camera`: one series each, x the view index. */
export function viewSeries(views: readonly ViewVersus[], camera: string): Series[] {
  const mine = views.filter((v) => v.camera === camera);
  const of = (pick: (v: ViewVersus) => number | undefined) =>
    mine.map((v) => ({ x: v.view, y: pick(v) ?? Number.NaN }));
  return [
    { name: "real", points: of((v) => v.real?.rms_axis_px) },
    { name: "twin", points: of((v) => v.twin?.rms_axis_px) },
  ];
}

/** An arrow of a residual map: its bin's centre (px) and its mean residual (px). */
export interface Arrow {
  x: number;
  y: number;
  du: number;
  dv: number;
  points: number;
}

/** The arrows of one side of a residual map: the bins with points. */
export function arrows(map: ResidualMap, side: "real" | "twin"): Arrow[] {
  const [cols, rows] = map.grid;
  const [w, h] = map.size;
  return map[side].flatMap((b, i) =>
    b.points === 0
      ? []
      : [
          {
            x: ((i % cols) + 0.5) * (w / cols),
            y: (Math.floor(i / cols) + 0.5) * (h / rows),
            du: b.du_px,
            dv: b.dv_px,
            points: b.points,
          },
        ],
  );
}

/** The longest mean residual over both sides of a map (px), to scale its arrows alike. */
export function longest(map: ResidualMap): number {
  let max = 0;
  for (const b of [...map.real, ...map.twin]) if (b.points > 0) max = Math.max(max, Math.hypot(b.du_px, b.dv_px));
  return max;
}
