/**
 * The camera wall's line about its Rendered source: which dataset, which capture the tiles show
 * (and how far the playhead is from it, with a step to the previous and next capture), what the
 * frames were exposed and lit with — all from the dataset's own files — and how much the
 * detection residuals are magnified. Labelled as a synthetic render throughout.
 */

import { Badge, Button, Select } from "@vitavision/ui";
import { type Playhead, usePlayhead } from "@vitavision/workbench";
import { ChevronLeft, ChevronRight } from "lucide-react";

import type { DatasetIndex, PhotometricReport } from "../../kernel/renderedDataset";
import { ms, seconds, us } from "../../units";
import { type BakedCapture, nearestCapture, stepCapture } from "./frames";

/** The residual magnifications offered. */
export const RESIDUAL_SCALES = [1, 10, 50, 200] as const;

/** The exposure of a frame kind, in the report's words. */
export function exposureText(report: PhotometricReport | null, laser: boolean): string {
  if (!report) return "not a photometric render";
  if (laser) {
    const frame = report.laser_frame;
    if (!frame) return "laser frame: the target exposure, the light dimmed";
    return `exposure ${us(frame.exposure_s)} · gain ×${frame.gain ?? 1}`;
  }
  const times = [...new Set(report.cameras.map((c) => c.exposure.exposure_s))];
  const gains = [...new Set(report.cameras.map((c) => c.gain_dn_per_electron))];
  const time = times.length === 1 ? ms(times[0]!) : `${ms(Math.min(...times))}–${ms(Math.max(...times))}`;
  const gain = gains.length === 1 ? `${gains[0]!.toPrecision(3)} DN/e⁻` : "gain per camera";
  return `exposure ${time} · ${gain} · ${report.cameras[0]?.bits ?? "?"} bit`;
}

/** The dataset's folder name. */
export function datasetName(output: string): string {
  return (
    output
      .replace(/[\\/]+$/, "")
      .split(/[\\/]/)
      .at(-1) ?? output
  );
}

/** The scene lights and the samples a render was made with. */
function lightsText(index: DatasetIndex): string {
  const lights = index.render?.lights ?? [];
  const text =
    lights.length === 0 ? "no scene light" : lights.map((l) => `${l.id} ${l.power_w.toPrecision(3)} W`).join(", ");
  return index.render ? `${text} · ${index.render.samples} spp` : text;
}

export function RenderedBar({
  index,
  pose,
  captures,
  playhead,
  laser,
  scale,
  onScale,
}: {
  /** The cell's dataset, if it has one. */
  index: DatasetIndex | null;
  /** A render of one pose, and whether sample `k` is at it. */
  pose: { index: DatasetIndex; at: (k: number) => boolean } | null;
  captures: readonly BakedCapture[];
  playhead: Playhead;
  laser: boolean;
  scale: number;
  onScale: (scale: number) => void;
}) {
  const k = usePlayhead(playhead);
  const atPose = pose !== null && pose.at(k);
  const shown = atPose ? pose.index : index;
  const near = index ? nearestCapture(captures, k) : null;
  const dt = near ? (k - near.k) * playhead.dt : 0;
  const prev = stepCapture(captures, k, -1);
  const next = stepCapture(captures, k, 1);
  return (
    <div
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-line px-2 py-1 text-[11px] text-fg-muted"
      data-testid="rendered-bar"
    >
      <Badge tone="warning">synthetic render</Badge>
      {atPose ? (
        <span className="font-mono text-fg" title={pose.index.output} data-testid="rendered-dataset">
          this pose ({datasetName(pose.index.output)}, a render of the playhead)
        </span>
      ) : index ? (
        <span className="font-mono text-fg" title={index.output} data-testid="rendered-dataset">
          {datasetName(index.output)}
        </span>
      ) : (
        <span data-testid="rendered-dataset">no dataset; the playhead is not at the rendered pose</span>
      )}
      {index && (
        <span className="flex items-center gap-1">
          <Button
            size="sm"
            variant="ghost"
            icon={<ChevronLeft className="size-3.5" />}
            aria-label="Previous capture"
            disabled={prev === null}
            onClick={() => prev && playhead.set(prev.k)}
          />
          <span className="font-mono text-fg" data-testid="rendered-capture">
            {atPose ? "—" : (near?.id ?? "no capture")}
          </span>
          <Button
            size="sm"
            variant="ghost"
            icon={<ChevronRight className="size-3.5" />}
            aria-label="Next capture"
            disabled={next === null}
            onClick={() => next && playhead.set(next.k)}
          />
          {!atPose && near && dt !== 0 && (
            <span data-testid="rendered-offset">
              nearest capture, the playhead {dt > 0 ? "+" : "−"}
              {seconds(Math.abs(dt))} from it
            </span>
          )}
        </span>
      )}
      {shown && <span data-testid="rendered-exposure">{exposureText(shown.photometric, laser)}</span>}
      {shown && <span data-testid="rendered-lights">{lightsText(shown)}</span>}
      {!laser && shown && (
        <span className="flex items-center gap-1">
          residual
          <Select
            aria-label="Residual magnification"
            value={String(scale)}
            onValueChange={(v) => v !== "" && onScale(Number(v))}
            options={RESIDUAL_SCALES.map((s) => ({ value: String(s), label: `×${s}` }))}
            className="h-6 w-16 text-[11px]"
          />
        </span>
      )}
      {shown && shown.problems.length > 0 && (
        <span className="text-warn" title={shown.problems.join("\n")}>
          {shown.problems.length} file(s) did not read
        </span>
      )}
    </div>
  );
}
