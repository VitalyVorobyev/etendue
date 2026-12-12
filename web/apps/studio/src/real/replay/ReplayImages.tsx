/**
 * A replay's rendered images (P24e), camera by camera and view by view, with the true points, the
 * features calibration-rs detected and the replay calibration's residuals drawn over them.
 */

import {
  ImageStage,
  MeasureOverlay,
  type MeasurePrimitive,
  StageButton,
  StageReadout,
  StageToolbar,
  type StageView,
  useStage,
} from "@vitavision/stage2d";
import { Button, Empty, SegmentedControl, Select } from "@vitavision/ui";
import { ChevronLeft, ChevronRight, Crosshair, ScanEye } from "lucide-react";
import { useMemo, useState } from "react";

import { RESIDUAL_SCALES } from "../../calibrate/ResidualViews";
import { fileUrl } from "../../io/tauri";
import type { ReplayImage } from "../../kernel/replay";
import type { ReplayShown } from "../../state/replayRun";
import { residualPx } from "../../units";
import { type Layers, imageMarks, imageStats, residualRms } from "./marks";

function Overlay({ size, primitives }: { size: [number, number]; primitives: MeasurePrimitive[] }) {
  const stage = useStage();
  return (
    <MeasureOverlay
      nativeWidth={size[0]}
      nativeHeight={size[1]}
      primitives={primitives}
      strokeScale={stage.view.scale}
    />
  );
}

export function ReplayImages({
  shown,
  camera,
  onCamera,
}: {
  shown: ReplayShown;
  /** The camera shown (shared with the report's per-camera figures). */
  camera: string;
  onCamera: (camera: string) => void;
}) {
  const images = shown.images;
  const [index, setIndex] = useState(0);
  const [layers, setLayers] = useState<Layers>({ truth: true, detected: true });
  const [scale, setScale] = useState(100);
  // The zoom is kept from view to view of a camera, so one spot can be compared across views; a
  // camera or a replay of its own opens fit.
  const [zoom, setZoom] = useState<{ key: string; view: StageView } | null>(null);
  const [cursor, setCursor] = useState<{ x: number; y: number } | null>(null);
  const rms = useMemo(() => residualRms(images ?? []), [images]);
  const mine = useMemo(() => (images ?? []).filter((i) => i.camera === camera), [images, camera]);
  const k = Math.min(index, Math.max(0, mine.length - 1));
  const image: ReplayImage | undefined = mine[k];
  const stageKey = `${shown.folder}|${camera}|${image?.size.join("x") ?? ""}`;
  const view = zoom?.key === stageKey ? zoom.view : null;
  const marks = useMemo(() => (image ? imageMarks(image, layers, scale, rms) : []), [image, layers, scale, rms]);

  if (images === null) {
    return (
      <div className="grid h-full place-items-center">
        <Empty>Reading the replay's images and detections…</Empty>
      </div>
    );
  }
  if (shown.imagesError) {
    return (
      <div className="grid h-full place-items-center p-6 text-xs text-fg-muted">
        <p className="font-mono whitespace-pre-wrap">The images did not read: {shown.imagesError}</p>
      </div>
    );
  }
  const cameras = shown.report.cameras.map((c) => c.camera);
  const stats = image ? imageStats(image) : null;
  const go = (d: number) => setIndex(Math.max(0, Math.min(mine.length - 1, k + d)));
  return (
    <div className="flex h-full min-h-0 flex-col gap-2" data-testid="replay-images">
      <div className="flex flex-wrap items-center gap-2 text-xs">
        {cameras.length > 1 && (
          <Select
            aria-label="Replay camera"
            className="w-28"
            value={camera}
            options={cameras.map((c) => ({ value: c, label: c }))}
            onValueChange={(c) => c !== "" && onCamera(c)}
          />
        )}
        <Button
          size="sm"
          variant="ghost"
          aria-label="Previous view"
          icon={<ChevronLeft className="size-4" />}
          disabled={k === 0}
          onClick={() => go(-1)}
        />
        <span className="font-mono tabular-nums" data-testid="replay-view">
          {mine.length === 0 ? "no images" : `view ${k + 1} of ${mine.length} · ${image?.capture}`}
        </span>
        <Button
          size="sm"
          variant="ghost"
          aria-label="Next view"
          icon={<ChevronRight className="size-4" />}
          disabled={k >= mine.length - 1}
          onClick={() => go(1)}
        />
        {stats && (
          <span className="text-fg-muted" data-testid="replay-view-stats">
            {stats.detected} of {stats.expected} points detected
            {stats.rms !== null ? ` · residual RMS ${residualPx(stats.rms, 3)} over ${stats.residuals}` : ""}
          </span>
        )}
        <span className="ml-auto flex items-center gap-2 text-fg-muted">
          residuals ×
          <SegmentedControl
            aria-label="Residual magnification"
            size="sm"
            value={String(scale)}
            options={RESIDUAL_SCALES.map((s) => ({ value: String(s), label: String(s) }))}
            onValueChange={(v) => setScale(Number(v))}
          />
        </span>
      </div>
      {image ? (
        <ImageStage
          image={{ width: image.size[0], height: image.size[1] }}
          view={view}
          onView={(v) => setZoom({ key: stageKey, view: v })}
          initialView="fit"
          onHover={setCursor}
          label={`${camera} replay image`}
          className="min-h-0 flex-1"
          toolbar={
            <StageToolbar>
              <StageButton
                label="True points"
                pressed={layers.truth}
                onClick={() => setLayers((l) => ({ ...l, truth: !l.truth }))}
              >
                <Crosshair className="size-4" aria-hidden />
              </StageButton>
              <StageButton
                label="Detections and residuals"
                pressed={layers.detected}
                onClick={() => setLayers((l) => ({ ...l, detected: !l.detected }))}
              >
                <ScanEye className="size-4" aria-hidden />
              </StageButton>
            </StageToolbar>
          }
          readout={<StageReadout cursor={cursor} />}
        >
          <img
            src={fileUrl(`${shown.folder}/${image.image}`)}
            alt={`${camera} replay image ${image.capture}`}
            data-testid="replay-image"
            className="absolute inset-0 h-full w-full border border-line-strong"
            style={{ imageRendering: "pixelated" }}
            draggable={false}
          />
          <div className="absolute inset-0 overflow-hidden" data-testid="replay-marks" data-marks={marks.length}>
            <Overlay size={image.size} primitives={marks} />
          </div>
        </ImageStage>
      ) : (
        <div className="grid flex-1 place-items-center">
          <Empty>No images of {camera}.</Empty>
        </div>
      )}
      <p className="text-[11px] text-fg-muted">
        A blue cross is a true point the camera sees; a dot a feature calibration-rs detected, green within the replay's
        residual RMS, amber up to twice it, red beyond, its residual drawn magnified towards the estimate's projection
        (grey cross). An amber dot without a residual is a feature the calibration did not use.
      </p>
    </div>
  );
}
