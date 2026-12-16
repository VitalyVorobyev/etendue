import { Badge, Button, Table } from "@vitavision/ui";
import { ScanSearch } from "lucide-react";

import type { CameraSummary, Dataset } from "../kernel/native";
import type { Detection, Detections } from "../state/datasetRun";
import { px } from "../units";

const COLUMNS = [
  { key: "camera", header: "Camera", cell: (r: CameraSummary) => r.camera },
  { key: "ok", header: "Views ok", numeric: true, cell: (r: CameraSummary) => `${r.ok}/${r.views}` },
  { key: "matched", header: "Matched", numeric: true, cell: (r: CameraSummary) => `${r.matched}/${r.visible}` },
  { key: "bias", header: "Bias", numeric: true, cell: (r: CameraSummary) => px(r.bias_px, 4) },
  { key: "std", header: "Scatter", numeric: true, cell: (r: CameraSummary) => px(r.std_px, 4) },
  { key: "median", header: "Median", numeric: true, cell: (r: CameraSummary) => px(r.median_px, 4) },
  { key: "p95", header: "P95", numeric: true, cell: (r: CameraSummary) => px(r.p95_px, 4) },
  { key: "rms", header: "RMS", numeric: true, cell: (r: CameraSummary) => px(r.rms_px, 4) },
];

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

function Figure({ label, value, note }: { label: string; value: string; note: string }) {
  return (
    <div className="rounded border border-line bg-surface p-2">
      <div className="text-[11px] text-fg-muted">{label}</div>
      <div className="mt-0.5 font-mono text-sm font-semibold">{value}</div>
      <div className="font-mono text-[10px] text-fg-muted">{note}</div>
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
      <div className="p-3 text-xs text-fg-muted" data-testid="detection-panel">
        Render a dataset to compare its detections with the ground truth.
      </div>
    );
  }
  const all = pooled(dataset.detection);
  const { ellipse, photometric } = detections;
  return (
    <div className="flex h-full flex-col gap-3 overflow-auto p-3 text-xs" data-testid="detection-panel">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="font-medium text-fg">Detection against the ground truth</span>
        {dataset.detector && <Badge tone="info">{dataset.detector}</Badge>}
      </div>
      <div className="grid grid-cols-2 gap-2">
        <Figure label="Bias (mean offset)" value={px(all.bias, 4)} note={`RMS ${px(all.rms, 4)}`} />
        <Figure
          label="Scatter about it"
          value={px(all.scatter, 4)}
          note={`${all.matched} of ${all.visible} points matched`}
        />
      </div>
      {onDetect && (
        <div className="flex flex-wrap items-center gap-1.5">
          <Button
            size="sm"
            variant="ghost"
            icon={<ScanSearch className="size-3.5" />}
            disabled={running}
            onClick={() => onDetect(false)}
          >
            Detect (ellipse centres)
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<ScanSearch className="size-3.5" />}
            disabled={running}
            onClick={() => onDetect(true)}
          >
            Detect (photometric centres)
          </Button>
        </div>
      )}
      {ellipse && photometric && (
        <div
          className="grid grid-cols-4 gap-1 rounded border border-line p-2 font-mono text-[11px]"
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
      <Table columns={COLUMNS} rows={dataset.detection} rowKey={(r) => r.camera} caption="Per camera" />
    </div>
  );
}
