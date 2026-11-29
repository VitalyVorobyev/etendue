/**
 * Each view's residuals, real against twin: one camera's RMS per axis over the views as two
 * lines, and the table of every view. The twin's views are the real ones (the same robot poses
 * and points), so a view where the real line rises above the twin's is a view the models fit
 * worse than its noise.
 */

import { LineChart } from "@vitavision/charts";
import { Select, Table } from "@vitavision/ui";
import { useMemo, useState } from "react";

import type { TwinReport, ViewVersus } from "../kernel/real";
import { residual } from "../units";
import { viewSeries } from "./compare";
import { Num, Ratio } from "./Figures";

export function ViewChart({ report }: { report: TwinReport }) {
  const [chosen, setChosen] = useState<string | null>(null);
  const camera = report.cameras.find((c) => c === chosen) ?? report.cameras[0] ?? "";
  const series = useMemo(() => viewSeries(report.views, camera), [report, camera]);
  const rows = useMemo(() => report.views.filter((v) => v.camera === camera), [report, camera]);
  const ratio = (v: ViewVersus) => (v.real && v.twin ? v.real.rms_axis_px / v.twin.rms_axis_px : null);
  return (
    <div className="flex min-w-0 flex-col gap-3" data-testid="real-views">
      <div className="flex flex-wrap items-center gap-2 text-xs">
        {report.cameras.length > 1 && (
          <Select
            aria-label="Camera"
            value={camera}
            options={report.cameras.map((c) => ({ value: c, label: c }))}
            onValueChange={setChosen}
          />
        )}
        <span className="text-fg-muted">
          {rows.length} views of {camera}: the real run's residuals against its twin's first trial.
        </span>
      </div>
      <LineChart
        series={series}
        label={`Residual RMS per view, ${camera}`}
        xLabel="view"
        yLabel="RMS per axis (px)"
        variant="fluid"
        height={220}
      />
      <div className="max-h-96 overflow-auto">
        <Table
          columns={[
            { key: "view", header: "View", numeric: true, cell: (v: ViewVersus) => v.view, sortValue: (v) => v.view },
            { key: "points", header: "Points", numeric: true, cell: (v: ViewVersus) => v.real?.points ?? "—" },
            {
              key: "real",
              header: "Real RMS px",
              numeric: true,
              cell: (v: ViewVersus) => (
                <Num value={v.real?.rms_axis_px}>{v.real ? residual(v.real.rms_axis_px) : "—"}</Num>
              ),
              sortValue: (v) => v.real?.rms_axis_px ?? null,
              firstSort: "descending",
            },
            {
              key: "twin",
              header: "Twin RMS px",
              numeric: true,
              cell: (v: ViewVersus) => (
                <Num value={v.twin?.rms_axis_px}>{v.twin ? residual(v.twin.rms_axis_px) : "—"}</Num>
              ),
            },
            {
              key: "ratio",
              header: "Ratio",
              numeric: true,
              cell: (v: ViewVersus) => <Ratio value={ratio(v)} />,
              sortValue: ratio,
              firstSort: "descending",
            },
            {
              key: "max",
              header: "Real max px",
              numeric: true,
              cell: (v: ViewVersus) => <Num value={v.real?.max_px}>{v.real ? residual(v.real.max_px) : "—"}</Num>,
            },
          ]}
          rows={rows}
          rowKey={(v) => `${v.view}/${v.camera}`}
          caption="Residuals per view, real against twin"
        />
      </div>
    </div>
  );
}
