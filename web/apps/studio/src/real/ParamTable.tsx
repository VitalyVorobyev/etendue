/**
 * Each parameter of a real calibration beside its twin's: the real estimate with calibration-rs's
 * σ, the twin's σ and its scatter over the trials, the two ratios, and how far the real estimate
 * is from where its twin lands. With a twin that matches, real σ / twin σ is near 1 (or the view
 * scatter's root, which calibration-rs scales the real σ by) and std / σ near 1.
 */

import { Table } from "@vitavision/ui";
import { useMemo } from "react";

import { formatValue } from "../calibrate/ParamStatsView";
import type { TwinReport } from "../kernel/real";
import { type ParamRow, paramRows } from "./compare";
import { Num, Ratio } from "./Figures";

const value = (v: number | null | undefined) => (v == null ? undefined : v);

export function ParamTable({ report }: { report: TwinReport }) {
  const rows = useMemo(() => paramRows(report), [report]);
  const trials = report.trials;
  return (
    <div className="flex min-w-0 flex-col gap-3" data-testid="real-params">
      <p className="text-xs text-fg-muted">
        The real estimate with calibration-rs's σ, beside the twin's σ (the mean over its {trials} trials) and its
        scatter (their std). Real σ / twin σ near 1 means the real data constrains each parameter as the simulation does
        {report.view_scatter != null
          ? `; the real σ carry the view scatter, so expect about √${report.view_scatter.toFixed(2)} = ${Math.sqrt(report.view_scatter).toFixed(2)}`
          : ""}
        . Std / σ near 1 means calibration-rs's σ is right on the twin. The last column is the real estimate's distance
        from the twin's mean, in the twin's std. Hand-eye components are offsets in calibration-rs's tangent; they have
        σ, not a value. Outside 0.8–1.25 a ratio is tinted.
        {trials < 2 && " The twin needs two or more trials for its scatter."}
      </p>
      <div className="max-h-[32rem] overflow-auto">
        <Table
          columns={[
            { key: "label", header: "Parameter", cell: (r: ParamRow) => r.label, sortValue: (r) => r.label },
            { key: "unit", header: "Unit", cell: (r: ParamRow) => r.unit },
            {
              key: "value",
              header: "Estimate",
              numeric: true,
              cell: (r: ParamRow) => <Num value={r.value}>{r.value == null ? "—" : formatValue(r.value)}</Num>,
            },
            {
              key: "sigma",
              header: "Real σ",
              numeric: true,
              cell: (r: ParamRow) => <Num value={r.sigma}>{r.sigma == null ? "held fixed" : formatValue(r.sigma)}</Num>,
            },
            {
              key: "twin_sigma",
              header: "Twin σ",
              numeric: true,
              cell: (r: ParamRow) => <Num value={r.twin?.twin_sigma}>{formatValue(value(r.twin?.twin_sigma))}</Num>,
            },
            {
              key: "twin_std",
              header: "Twin std",
              numeric: true,
              cell: (r: ParamRow) => <Num value={r.twin?.twin_std}>{formatValue(value(r.twin?.twin_std))}</Num>,
            },
            {
              key: "sigma_ratio",
              header: "Real σ / twin σ",
              numeric: true,
              cell: (r: ParamRow) => <Ratio value={r.sigmaRatio} />,
              sortValue: (r) => r.sigmaRatio,
              firstSort: "descending",
            },
            {
              key: "std_ratio",
              header: "Std / σ",
              numeric: true,
              cell: (r: ParamRow) => <Ratio value={r.stdRatio} />,
              sortValue: (r) => r.stdRatio,
              firstSort: "descending",
            },
            {
              key: "distance",
              header: "Real − twin (std)",
              numeric: true,
              cell: (r: ParamRow) => (
                <Num value={r.twin?.distance_sigma}>
                  {r.twin ? `${r.twin.distance_sigma >= 0 ? "+" : ""}${r.twin.distance_sigma.toFixed(2)}` : "—"}
                </Num>
              ),
              sortValue: (r) => (r.twin ? Math.abs(r.twin.distance_sigma) : null),
              firstSort: "descending",
            },
          ]}
          rows={rows}
          rowKey={(r) => r.label}
          caption="Parameters, real against twin"
        />
      </div>
    </div>
  );
}
