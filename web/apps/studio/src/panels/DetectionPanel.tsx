import { Badge, Disclosure, InfoHint, SegmentedControl, Table } from "@vitavision/ui";

import type { CameraRms, DatasetIndex } from "../kernel/renderedDataset";
import type { CameraSummary, Dataset } from "../kernel/native";
import type { Detection, Detections } from "../state/datasetRun";
import { useWallFacts } from "../simulate/wallStore";
import { percent, px, residual } from "../units";

/** A header that does not wrap, its full name on hover. */
const head = (text: string, title: string) => (
  <span className="whitespace-nowrap" title={title}>
    {text}
  </span>
);

/**
 * Per camera, in px (the caption says so), to 3 decimals. The camera's cell carries the rest
 * (bias, scatter, median) on hover, so the row stays four figures wide.
 */
const COLUMNS = [
  {
    key: "camera",
    header: "Camera",
    cell: (r: CameraSummary) => (
      <span
        title={
          `${r.ok} of ${r.views} views read by the detector. Mean offset from the truth ${residual(r.bias_px, 3)} px, ` +
          `scatter about it ${residual(r.std_px, 3)} px, median ${residual(r.median_px, 3)} px.`
        }
      >
        {r.camera}
      </span>
    ),
  },
  {
    key: "found",
    header: head("Found", "Markers matched to the truth, of those the camera has in view"),
    numeric: true,
    cell: (r: CameraSummary) => `${r.matched}/${r.visible}`,
  },
  {
    key: "rms",
    header: head("Centre error", "RMS distance of the detected centres from the ground truth, px"),
    numeric: true,
    cell: (r: CameraSummary) => residual(r.rms_px, 3),
  },
  {
    key: "p95",
    header: head("P95", "95 % of the detected centres are closer to the truth than this, px"),
    numeric: true,
    cell: (r: CameraSummary) => residual(r.p95_px, 3),
  },
];

/** The detector's name and release: what its description says before the details. */
export function detectorName(description: string): string {
  return description.split(/ \(|,/)[0]!.trim();
}

/** The cameras' detections pooled, each weighted by its matched points. */
export interface Pooled {
  matched: number;
  /** The markers in view, where known: see {@link inView}. */
  visible: number;
  /** The length of the mean offset from the truth. */
  bias: number;
  /** The scatter about that mean: `sqrt(rms² − bias²)`. */
  scatter: number;
  rms: number;
  /** The 95th percentile of the distance, as the detector's summary pools it. */
  p95: number;
}

export function pooled(rows: readonly CameraSummary[]): Pooled {
  let matched = 0;
  let visible = 0;
  let bx = 0;
  let by = 0;
  let sq = 0;
  let p95 = 0;
  for (const r of rows) {
    matched += r.matched;
    visible += r.visible;
    bx += r.bias_x_px * r.matched;
    by += r.bias_y_px * r.matched;
    sq += r.rms_px * r.rms_px * r.matched;
    p95 += r.p95_px * r.matched;
  }
  if (matched === 0) return { matched, visible, bias: 0, scatter: 0, rms: 0, p95: 0 };
  const bias = Math.hypot(bx / matched, by / matched);
  const rms = Math.sqrt(sq / matched);
  return { matched, visible, bias, scatter: Math.sqrt(Math.max(0, rms * rms - bias * bias)), rms, p95: p95 / matched };
}

/**
 * `rows` with each camera's `visible` the markers it has in view (`index.inView`: every ground-truth
 * test passed, as a tile's header counts). The detector's own `visible` is every marker that
 * projects, on the frame or not, behind the cover or not: the whole board in each view. The rows
 * as they are where the index is not of this dataset.
 */
export function inView(rows: CameraSummary[], index: DatasetIndex | null, output: string): CameraSummary[] {
  if (!index || index.output !== output) return rows;
  const seen = new Map(index.inView.map((c) => [c.camera, c.points]));
  return rows.map((r) => ({ ...r, visible: Math.max(seen.get(r.camera) ?? r.visible, r.matched) }));
}

/** The dataset's calibration RMS reprojection error, its cameras pooled by their points. */
export function reprojection(calibration: readonly CameraRms[]): number | null {
  const points = calibration.reduce((n, c) => n + c.points, 0);
  if (points === 0) return null;
  return Math.sqrt(calibration.reduce((sq, c) => sq + c.rmsPx * c.rmsPx * c.points, 0) / points);
}

export type Centres = "ellipse" | "photometric";

/**
 * How the shown detection found a ring grid's marker centres: the one of `detections` it is, else
 * what its description says; `null` where it says nothing (not a ring grid).
 */
export function centresOf(dataset: Dataset, detections: Detections): Centres | null {
  for (const key of ["ellipse", "photometric"] as const) {
    if (detections[key]?.detection === dataset.detection) return key;
  }
  const text = dataset.detector ?? "";
  return /photometric/i.test(text) ? "photometric" : /ellipse/i.test(text) ? "ellipse" : null;
}

/** One headline figure: a plain label, the value, and a note under it; the full meaning on hover. */
export function Figure({
  label,
  title,
  value,
  note,
  testId,
}: {
  label: string;
  title: string;
  value: string;
  note: string;
  testId: string;
}) {
  return (
    <div className="min-w-0 rounded border border-line bg-surface px-2 py-1" title={title} data-testid={testId}>
      <div className="truncate text-[11px] text-fg-muted">{label}</div>
      <div className="truncate font-mono text-[13px] font-semibold tabular-nums">{value}</div>
      <div className="truncate font-mono text-[10px] text-fg-muted tabular-nums">{note}</div>
    </div>
  );
}

function CompareRow({ label, found }: { label: string; found: Detection }) {
  const p = pooled(found.detection);
  return (
    <>
      <span>{label}</span>
      <span>{px(p.bias, 4)}</span>
      <span>{px(p.scatter, 4)}</span>
      <span>{px(p.rms, 4)}</span>
    </>
  );
}

const CENTRES: { value: Centres; label: string }[] = [
  { value: "ellipse", label: "ellipse" },
  { value: "photometric", label: "photometric" },
];

/**
 * A rendered dataset's detections against its ground truth, as three figures: how many of the
 * markers in view were found, how far the found centres are from the truth, and what the
 * calibration's reprojection error is. The detail (bias, scatter, P95, each camera) is on hover or
 * behind "Per camera". It measures the detector on these renders, not on a real camera's images.
 */
export function DetectionPanel({
  dataset,
  detections,
  running,
  onDetect,
}: {
  dataset: Dataset | null;
  detections: Detections;
  running: boolean;
  /** Detect again with a ring grid's centres from the photometric fit or the ellipses; `null` where it cannot. */
  onDetect: ((ringgridPhotometric: boolean) => void) | null;
}) {
  const { index } = useWallFacts();
  if (!dataset || dataset.detection.length === 0) {
    return (
      <p className="text-xs text-fg-muted" data-testid="detection-panel">
        Render a dataset to compare its detections with the ground truth.
      </p>
    );
  }
  const rows = inView(dataset.detection, index, dataset.output);
  const all = pooled(rows);
  const reproj = index && index.output === dataset.output ? reprojection(index.calibration) : null;
  const { ellipse, photometric } = detections;
  const centres = centresOf(dataset, detections);
  return (
    <div className="flex min-w-0 flex-col gap-2 text-xs" data-testid="detection-panel">
      <div className="grid grid-cols-3 gap-1.5">
        <Figure
          testId="detection-found"
          label="Found"
          title={`Markers detected and matched to the truth, of the ${all.visible} the cameras have in view over all their views (synthetic render).`}
          value={all.visible > 0 ? percent(all.matched / all.visible) : "—"}
          note={`${all.matched}/${all.visible}`}
        />
        <Figure
          testId="detection-error"
          label="Centre error"
          title={
            `RMS distance of the ${all.matched} detected marker centres from their ground-truth positions in the rendered ` +
            `images. Mean offset (bias) ${px(all.bias, 3)}, scatter about it ${px(all.scatter, 3)}, 95th percentile ` +
            `${px(all.p95, 3)}. A synthetic render, measured against the ground truth: not the calibration's reprojection error.`
          }
          value={px(all.rms, 3)}
          note={`bias ${residual(all.bias, 3)}`}
        />
        <Figure
          testId="detection-reprojection"
          label="Reprojection"
          title={
            reproj === null
              ? "The calibration's RMS reprojection error. Calibrate this dataset to see it."
              : "The dataset's calibration: RMS distance of the detected centres from where the calibrated model projects the " +
                "board, all cameras together. It can be smaller than the centre error: a calibration absorbs part of a " +
                "systematic offset of the centres (a bias common to all of them) into its parameters."
          }
          value={reproj === null ? "—" : px(reproj, 3)}
          note={reproj === null ? "not calibrated" : "calibration"}
        />
      </div>
      <div className="flex min-w-0 items-center gap-1.5 text-[11px] text-fg-muted">
        <span className="shrink-0">Detector</span>
        {dataset.detector && (
          <Badge tone="info" className="min-w-0">
            <span className="min-w-0 truncate">{detectorName(dataset.detector)}</span>
          </Badge>
        )}
        {centres && onDetect === null && <span data-testid="detection-centres">{centres} centres</span>}
        {dataset.detector && <InfoHint label="About the detector">{dataset.detector}</InfoHint>}
        {dataset.detector && <span className="sr-only">{dataset.detector}</span>}
      </div>
      {onDetect && centres && (
        <div className="flex min-w-0 items-center gap-1.5 text-[11px] text-fg-muted" data-testid="detection-centres">
          <span
            className="shrink-0"
            title="How a ring grid's marker centres are found. The numbers above are of the one selected; the other detects the rendered images again."
          >
            Centres
          </span>
          <SegmentedControl
            aria-label="Ring centres"
            value={centres}
            disabled={running}
            options={CENTRES}
            onValueChange={(v) => v !== centres && onDetect(v === "photometric")}
          />
        </div>
      )}
      {ellipse && photometric && (
        <div
          className="grid grid-cols-[auto_repeat(3,minmax(0,1fr))] gap-x-2 gap-y-0.5 rounded border border-line px-2 py-1 font-mono text-[11px] tabular-nums [&>span:not(:nth-child(4n+1))]:text-right"
          data-testid="detection-compare"
        >
          <span className="text-fg-muted">Centres</span>
          <span className="text-fg-muted" title="The mean offset from the truth">
            Bias
          </span>
          <span className="text-fg-muted" title="The scatter about the mean offset">
            Scatter
          </span>
          <span className="text-fg-muted" title="RMS distance from the truth">
            RMS
          </span>
          <CompareRow label="ellipse" found={ellipse} />
          <CompareRow label="photometric" found={photometric} />
        </div>
      )}
      <Disclosure summary="Per camera" count={rows.length} defaultOpen={false}>
        <Table columns={COLUMNS} rows={rows} rowKey={(r) => r.camera} caption="Per camera, centre error in px" />
      </Disclosure>
    </div>
  );
}
