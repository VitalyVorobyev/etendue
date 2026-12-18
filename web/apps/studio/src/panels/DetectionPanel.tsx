import { Badge, Button, InfoHint, Table } from "@vitavision/ui";

import type { CameraSummary, Dataset } from "../kernel/native";
import type { Detection, Detections } from "../state/datasetRun";
import { RowLabel, Rows } from "./controls/Fold";
import { px, residual } from "../units";

/** A header that does not wrap, its full name on hover. */
const head = (text: string, title: string) => (
  <span className="whitespace-nowrap" title={title}>
    {text}
  </span>
);

/**
 * Per camera, in px (the caption says so), to 3 decimals: what the panel's width holds. The
 * median is the P95's on hover; the RMS is the Dataset fold's (its "RMS vs GT").
 */
const COLUMNS = [
  { key: "camera", header: "Camera", cell: (r: CameraSummary) => r.camera },
  {
    key: "ok",
    header: head("Views ok", "Views the detector read, of the camera's views"),
    numeric: true,
    cell: (r: CameraSummary) => `${r.ok}/${r.views}`,
  },
  {
    key: "matched",
    header: head("Matched", "Points matched to the truth, of those visible"),
    numeric: true,
    cell: (r: CameraSummary) => `${r.matched}/${r.visible}`,
  },
  {
    key: "bias",
    header: head("Bias", "The mean offset from the truth"),
    numeric: true,
    cell: (r: CameraSummary) => residual(r.bias_px, 3),
  },
  {
    key: "std",
    header: head("Scatter", "The scatter about the mean offset"),
    numeric: true,
    cell: (r: CameraSummary) => residual(r.std_px, 3),
  },
  {
    key: "p95",
    header: head("P95", "95th percentile of the error; a value's tooltip gives the median and the RMS"),
    numeric: true,
    cell: (r: CameraSummary) => (
      <span title={`median ${residual(r.median_px, 3)} · RMS ${residual(r.rms_px, 3)} px`}>
        {residual(r.p95_px, 3)}
      </span>
    ),
  },
];

/** The detector's name and release: what its description says before the details. */
export function detectorName(description: string): string {
  return description.split(/ \(|,/)[0]!.trim();
}

/** The cameras' detections pooled, each weighted by its matched points. */
export interface Pooled {
  matched: number;
  visible: number;
  /** The length of the mean offset from the truth. */
  bias: number;
  /** The scatter about that mean: `sqrt(rms² − bias²)`. */
  scatter: number;
  rms: number;
}

export function pooled(rows: readonly CameraSummary[]): Pooled {
  let matched = 0;
  let visible = 0;
  let bx = 0;
  let by = 0;
  let sq = 0;
  for (const r of rows) {
    matched += r.matched;
    visible += r.visible;
    bx += r.bias_x_px * r.matched;
    by += r.bias_y_px * r.matched;
    sq += r.rms_px * r.rms_px * r.matched;
  }
  if (matched === 0) return { matched, visible, bias: 0, scatter: 0, rms: 0 };
  const bias = Math.hypot(bx / matched, by / matched);
  const rms = Math.sqrt(sq / matched);
  return { matched, visible, bias, scatter: Math.sqrt(Math.max(0, rms * rms - bias * bias)), rms };
}

function Figure({ label, title, value, note }: { label: string; title: string; value: string; note: string }) {
  return (
    <div className="min-w-0 rounded border border-line bg-surface px-2 py-1">
      <div className="flex items-baseline justify-between gap-1.5">
        <span className="truncate text-[11px] text-fg-muted" title={title}>
          {label}
        </span>
        <span className="shrink-0 font-mono text-[13px] font-semibold tabular-nums">{value}</span>
      </div>
      <div className="truncate text-right font-mono text-[10px] text-fg-muted tabular-nums" title={note}>
        {note}
      </div>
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

/**
 * A rendered dataset's detections against its ground truth: how far the detector is from the
 * truth on average (bias), how much it scatters about that, and, for a ring grid, the same with
 * each way of finding the marker centres. It measures the detector on these renders, not on a
 * real camera's images.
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
  if (!dataset || dataset.detection.length === 0) {
    return (
      <p className="text-xs text-fg-muted" data-testid="detection-panel">
        Render a dataset to compare its detections with the ground truth.
      </p>
    );
  }
  const all = pooled(dataset.detection);
  const { ellipse, photometric } = detections;
  return (
    <div className="flex min-w-0 flex-col gap-2 text-xs" data-testid="detection-panel">
      {dataset.detector && (
        <div className="flex min-w-0 items-center gap-1.5">
          <span className="shrink-0 text-[11px] text-fg-muted">Detector</span>
          <Badge tone="info" className="min-w-0">
            <span className="min-w-0 truncate">{detectorName(dataset.detector)}</span>
          </Badge>
          <InfoHint label="About the detector">{dataset.detector}</InfoHint>
          <span className="sr-only">{dataset.detector}</span>
        </div>
      )}
      <div className="grid grid-cols-2 gap-1.5">
        <Figure
          label="Bias"
          title="The mean offset from the truth"
          value={px(all.bias, 4)}
          note={`RMS ${px(all.rms, 4)}`}
        />
        <Figure
          label="Scatter"
          title="The scatter about the mean offset"
          value={px(all.scatter, 4)}
          note={`${all.matched}/${all.visible} matched`}
        />
      </div>
      {onDetect && (
        <Rows>
          <RowLabel title="Detect the rendered images again, with a ring grid's centres from…">Detect</RowLabel>
          <span className="flex min-w-0 items-center gap-1">
            <Button
              size="sm"
              className="h-6 px-2 text-[11px]"
              aria-label="Detect (ellipse centres)"
              disabled={running}
              onClick={() => onDetect(false)}
            >
              ellipse centres
            </Button>
            <Button
              size="sm"
              className="h-6 px-2 text-[11px]"
              aria-label="Detect (photometric centres)"
              disabled={running}
              onClick={() => onDetect(true)}
            >
              photometric centres
            </Button>
          </span>
        </Rows>
      )}
      {ellipse && photometric && (
        <div
          className="grid grid-cols-[auto_repeat(3,minmax(0,1fr))] gap-x-2 gap-y-0.5 rounded border border-line px-2 py-1 font-mono text-[11px] tabular-nums [&>span:not(:nth-child(4n+1))]:text-right"
          data-testid="detection-compare"
        >
          <span className="text-fg-muted">Centres</span>
          <span className="text-fg-muted">Bias</span>
          <span className="text-fg-muted">Scatter</span>
          <span className="text-fg-muted">RMS</span>
          <CompareRow label="ellipse" found={ellipse} />
          <CompareRow label="photometric" found={photometric} />
        </div>
      )}
      <Table columns={COLUMNS} rows={dataset.detection} rowKey={(r) => r.camera} caption="Per camera (px)" />
    </div>
  );
}
