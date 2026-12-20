/**
 * The Calibrate workspace's second half (P13): calibrate the generated dataset natively with
 * calibration-rs and compare every result with the ground truth. The observations are the
 * ground truth's (exact, or with controlled noise over several trials) or the detector's.
 */

import { Histogram } from "@vitavision/charts";
import { Badge, Button, Callout, InfoHint, ProgressBar, SegmentedControl, Select, Table, Tabs } from "@vitavision/ui";
import { Play, Square } from "lucide-react";
import { useState } from "react";

import type { LibraryItem } from "@etendue/wasm";

import type { CalibrateOptions, CalibrationReport, CalibrationRow, Dataset, RowStats } from "../kernel/native";
import { KeptRuns } from "../calibrate/KeptRuns";
import {
  AUTO_PROCEDURE,
  ProcedureChoice,
  type ProcedureState,
  procedureProblem,
  runProcedure,
} from "../calibrate/ProcedureChoice";
import { ParamStatsView } from "../calibrate/ParamStatsView";
import { ResidualViews, type ViewChoice } from "../calibrate/ResidualViews";
import { runName } from "../calibrate/runs";
import { SolverView, VerdictBadge, WORKFLOW } from "../calibrate/SolverView";
import { type CalibrateForm, NoiseFields, SourceControl, noiseOf, type Source } from "../calibrate/observationForm";
import { type CalibrationRunner, useCalibrationRun } from "../state/calibrationRun";
import { RowLabel, Rows } from "./controls/Fold";
import { residualPx } from "../units";

/** The result's tabs. */
type ResultTab = "errors" | "views" | "parameters" | "solver";

/** How much the 3-D view exaggerates the estimate's offsets from the truth. */
export const ESTIMATE_SCALES = [1, 10, 100, 1000] as const;

const sci = (v: number) => (Number.isFinite(v) ? v.toExponential(3) : "—");

/** The cover a calibration models over the target (`etendue calibrate --cover-model`). */
type CoverChoice = "auto" | NonNullable<CalibrateOptions["coverModel"]>;

const COVER_CHOICES: { value: CoverChoice; label: string }[] = [
  { value: "auto", label: "Auto (the dataset's cover)" },
  { value: "stated", label: "Stated thickness" },
  { value: "estimate", label: "Estimate the thickness" },
  { value: "none", label: "No cover" },
];

function verdict(row: CalibrationRow, gated: boolean): { text: string; tone: "normal" | "defect" | "warning" } | null {
  if (row.limit == null) return null;
  const within = row.value <= row.limit;
  if (gated) return within ? { text: "PASS", tone: "normal" } : { text: "FAIL", tone: "defect" };
  return within ? null : { text: "outside", tone: "warning" };
}

function RowsTable({ report }: { report: CalibrationReport }) {
  return (
    <Table
      columns={[
        { key: "label", header: "Quantity", cell: (r: CalibrationRow) => r.label },
        { key: "value", header: "Error", numeric: true, cell: (r: CalibrationRow) => sci(r.value) },
        {
          key: "limit",
          header: "Limit",
          numeric: true,
          cell: (r: CalibrationRow) => (r.limit === undefined ? "" : `≤ ${r.limit}`),
        },
        {
          key: "verdict",
          header: "",
          cell: (r: CalibrationRow) => {
            const v = verdict(r, report.gated);
            return v ? <Badge tone={v.tone}>{v.text}</Badge> : null;
          },
        },
      ]}
      rows={report.rows}
      rowKey={(r) => r.label}
      caption="Calibrated against the ground truth"
    />
  );
}

function StatsTable({ stats, trials }: { stats: RowStats[]; trials: number }) {
  return (
    <Table
      columns={[
        { key: "label", header: "Quantity", cell: (r: RowStats) => r.label },
        { key: "mean", header: "Mean", numeric: true, cell: (r: RowStats) => sci(r.mean) },
        { key: "std", header: "Std", numeric: true, cell: (r: RowStats) => sci(r.std) },
        { key: "max", header: "Max", numeric: true, cell: (r: RowStats) => sci(r.max) },
        {
          key: "limit",
          header: "Limit",
          numeric: true,
          cell: (r: RowStats) => (r.limit === undefined ? "" : `≤ ${r.limit}`),
        },
      ]}
      rows={stats}
      rowKey={(r) => r.label}
      caption={`Spread over ${trials} trials`}
    />
  );
}

export function CalibratePanel({
  dataset,
  cameras,
  lasers,
  runner,
  form,
  onForm,
  scale,
  onScale,
  runsFolder,
  view,
  onView,
  residualScale,
  onResidualScale,
  procedures,
  tilted,
  saveProcedure,
}: {
  dataset: Dataset;
  cameras: string[];
  lasers: boolean;
  /** Every procedure the project sees, by reference. */
  procedures: ReadonlyMap<string, LibraryItem>;
  /** Whether the scene's cameras tilt (Scheimpflug). */
  tilted: boolean;
  /** Where an edited procedure can be kept; `null` where nothing is writable. */
  saveProcedure: { where: string; put: (item: LibraryItem) => Promise<boolean> } | null;
  runner: CalibrationRunner;
  form: CalibrateForm;
  onForm: (form: CalibrateForm) => void;
  /** The 3-D view's exaggeration of the estimate. */
  scale: number;
  onScale: (scale: number) => void;
  /** Where runs are kept: the project's `runs/`, or the dataset's own. */
  runsFolder: string;
  /** The view whose residuals the camera view shows. */
  view: ViewChoice | null;
  onView: (view: ViewChoice) => void;
  /** The camera view's magnification of the residuals. */
  residualScale: number;
  onResidualScale: (scale: number) => void;
}) {
  const { source, noise } = form;
  const setSource = (s: Source) => onForm({ ...form, source: s });
  const [camera, setCamera] = useState<string>("");
  // "auto": the dataset's cover, stated, where its workflow models one (no `coverModel` sent).
  const [coverModel, setCoverModel] = useState<CoverChoice>("auto");
  const [tab, setTab] = useState<ResultTab>("errors");
  const [procedure, setProcedure] = useState<ProcedureState>(AUTO_PROCEDURE);
  const procedureBlocked = procedureProblem(procedure);
  const { running, result, failure, kept } = useCalibrationRun(runner);
  const detectedAvailable = dataset.render !== null && dataset.detection.length > 0;

  const options = (): CalibrateOptions => ({
    ...(source === "noisy"
      ? {
          // A scene without lasers has no stripe to perturb: its run says so.
          noise: { ...noiseOf(noise), ...(lasers ? {} : { laser_sigma_px: 0 }) },
          trials: Math.max(1, Math.round(noise.trials)),
        }
      : {}),
    ...(source === "detected" ? { detected: true } : {}),
    ...(camera !== "" ? { camera } : {}),
    ...(coverModel !== "auto" ? { coverModel } : {}),
    ...(() => {
      const p = runProcedure(procedure, procedures);
      return p ? { procedure: p } : {};
    })(),
  });
  const shown = result?.dir === dataset.output ? result.run : null;
  const first = shown?.reports[0] ?? null;
  const features = first?.residuals.features ?? [];
  const params = shown?.param_stats ?? [];
  const tabs: { id: ResultTab; label: string; disabled?: boolean; title?: string }[] = [
    { id: "errors", label: "Errors" },
    {
      id: "views",
      label: "Per view",
      disabled: features.length === 0,
      ...(features.length === 0 ? { title: "This run has no per-point residuals" } : {}),
    },
    {
      id: "parameters",
      label: "Parameters",
      disabled: params.length === 0,
      ...(params.length === 0 ? { title: "Calibrate with noise over two or more trials" } : {}),
    },
    { id: "solver", label: "Solver" },
  ];
  // A tab the shown run has nothing for falls back to the errors.
  const active = tabs.find((t) => t.id === tab && !t.disabled)?.id ?? "errors";

  return (
    <div className="@container flex min-w-0 flex-col gap-3" data-testid="calibrate-panel">
      <Rows>
        <SourceControl value={source} onChange={setSource} detected={detectedAvailable} />
        {!lasers && cameras.length > 1 && (
          <>
            <RowLabel>Cameras</RowLabel>
            <Select
              aria-label="Calibrate cameras"
              value={camera === "" ? "__rig" : camera}
              options={[
                { value: "__rig", label: "The rig" },
                ...cameras.map((c) => ({ value: c, label: `${c} alone` })),
              ]}
              onValueChange={(v) => setCamera(v === "__rig" ? "" : v)}
              className="h-6 text-xs [&>span:first-child]:truncate"
            />
          </>
        )}
        <RowLabel title="Target cover">Cover</RowLabel>
        <Select
          aria-label="Target cover model"
          value={coverModel}
          options={COVER_CHOICES}
          onValueChange={(v) => {
            const choice = COVER_CHOICES.find((c) => c.value === v);
            if (choice) setCoverModel(choice.value);
          }}
          className="h-6 text-xs [&>span:first-child]:truncate"
        />
      </Rows>
      <ProcedureChoice
        state={procedure}
        onChange={setProcedure}
        procedures={procedures}
        cameras={cameras}
        lasers={lasers}
        tilted={tilted}
        save={saveProcedure}
        disabled={running !== null}
      />
      {source === "noisy" && (
        <NoiseFields
          noise={noise}
          onChange={(n) => onForm({ ...form, noise: n })}
          lasers={lasers}
          trials
          disabled={running !== null}
        />
      )}
      <div className="flex items-center gap-2">
        {running ? (
          <Button icon={<Square className="size-3.5" />} variant="ghost" onClick={runner.cancel}>
            Cancel
          </Button>
        ) : (
          <Button
            variant="primary"
            icon={<Play className="size-3.5" />}
            disabled={procedureBlocked !== null}
            title={procedureBlocked ?? undefined}
            onClick={() => {
              const o = options();
              runner.start(dataset.output, o, runsFolder, runName(dataset.output, o, new Date()));
            }}
          >
            Calibrate
          </Button>
        )}
        <InfoHint label="About the calibration">
          Calibrates this dataset with calibration-rs, natively, and compares every intrinsic, rig transform, hand-eye
          and laser plane with the ground truth. On exact observations this is the closed-loop check: every quantity
          must match the truth within its tolerance.
        </InfoHint>
      </div>
      {running && (
        <ProgressBar
          fraction={running.total > 0 ? running.done / running.total : 0}
          label={`Calibrating: ${running.done} of ${running.total}`}
          aria-label="Calibration"
        />
      )}
      {failure && (
        <Callout tone="error" title="Calibration failed">
          <p className="font-mono text-xs whitespace-pre-wrap">{failure}</p>
        </Callout>
      )}
      {first && shown && (
        <div className="flex flex-col gap-3" data-testid="calibration-result">
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1 text-xs">
            <span className="font-medium">{WORKFLOW[first.workflow]}</span>
            <span className="text-fg-muted">
              {first.cameras.join(", ")} · {first.views} views · {first.points} points
              {first.laser_pixels > 0 ? ` · ${first.laser_pixels} laser pixels` : ""}
            </span>
            {result && <span className="font-mono text-xs text-fg-muted">{result.name}</span>}
            {first.gated ? (
              <Badge tone={first.pass ? "normal" : "defect"}>Closed-loop check: {first.pass ? "PASS" : "FAIL"}</Badge>
            ) : (
              <Badge tone="neutral">Closed-loop limits for reference</Badge>
            )}
            {first.quality && <VerdictBadge verdict={first.quality.verdict} />}
          </div>
          <p
            className="font-mono text-[11px] text-fg-muted"
            title="Distance in pixels between each detected point and where the calibrated model projects it. Mean and max are of the distance; rms per axis is the RMS of the x and y residuals taken separately, so about 0.71 times the RMS distance that the Results and the camera tiles call reprojection."
            data-testid="calibration-residuals"
          >
            reprojection: mean {residualPx(first.residuals.mean_px)} · rms per axis{" "}
            {residualPx(first.residuals.rms_axis_px)} · max {residualPx(first.residuals.max_px)} over{" "}
            {first.residuals.count} points
          </p>
          {first.estimate.offsets && (
            <div className="flex items-center gap-2 text-[11px] text-fg-muted" data-testid="estimate-scale">
              <span>3-D errors</span>
              <InfoHint label="About the 3-D estimate">
                The 3-D view draws the estimate over the truth in the warning colour, its errors times this factor.
              </InfoHint>
              <SegmentedControl
                aria-label="Exaggeration"
                value={String(scale)}
                options={ESTIMATE_SCALES.map((s) => ({ value: String(s), label: `×${s}` }))}
                onValueChange={(v) => onScale(Number(v))}
              />
            </div>
          )}
          <Tabs items={tabs} active={active} onSelect={setTab} label="Calibration result" idPrefix="calibration" />
          <div
            role="tabpanel"
            id={`calibration-panel-${active}`}
            aria-labelledby={`calibration-tab-${active}`}
            className="min-w-0"
          >
            {active === "errors" && (
              <div className="grid gap-4 @4xl:grid-cols-[minmax(0,3fr)_minmax(0,2fr)]">
                <div className="min-w-0">
                  {shown.row_stats ? (
                    <StatsTable stats={shown.row_stats} trials={shown.reports.length} />
                  ) : (
                    <RowsTable report={first} />
                  )}
                </div>
                <Histogram
                  values={first.residuals.errors_px}
                  bins={40}
                  label="Reprojection errors"
                  xLabel="error"
                  unit="px"
                  yLabel="points"
                  variant="fluid"
                  height={180}
                  footer={`${shown.reports.length > 1 ? "First trial. " : ""}Mean per camera: ${first.residuals.per_camera_mean_px
                    .map((m, i) => `${first.cameras[i] ?? i} ${residualPx(m)}`)
                    .join(", ")}`}
                />
              </div>
            )}
            {active === "views" && (
              <ResidualViews
                features={features}
                trials={shown.reports.length}
                selected={view}
                onSelect={onView}
                scale={residualScale}
                onScale={onResidualScale}
              />
            )}
            {active === "parameters" && <ParamStatsView stats={params} reports={shown.reports} />}
            {active === "solver" && <SolverView reports={shown.reports} />}
          </div>
        </div>
      )}
      <KeptRuns
        folder={runsFolder}
        dataset={dataset.output}
        kept={kept}
        shown={result?.dir === dataset.output ? result.name : null}
        onShow={(r) => runner.show(dataset.output, r)}
      />
    </div>
  );
}
