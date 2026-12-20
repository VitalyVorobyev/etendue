/**
 * What the Rendered source draws in each tile of the camera wall: the detector's output over the
 * Blender frame (`RenderedLayer`), and the figures in the tile's header (`RenderedBadge`): markers
 * found of those in view and the RMS error of their centres, or in a laser frame the extracted
 * stripe's; and a calibration's reprojection RMS of the camera, when the dataset has one.
 */

import { type Playhead, usePlayhead } from "@vitavision/workbench";

import type { CameraRms } from "../../kernel/renderedDataset";
import { Overlay } from "../../panels/CameraView";
import { residual } from "../../units";
import { type Frame, detectionMarks, stripeMarks } from "./frames";
import { type RenderedSource, useCaptureMarks } from "./source";

/** The wall's two rendered sources: the cell's dataset, and a render of one pose. */
export interface Sources {
  dataset: RenderedSource | null;
  preview: RenderedSource | null;
}

function useView(sources: Sources, camera: string, frame: Frame) {
  const image = frame.kind === "image";
  const source = image && frame.preview ? sources.preview : sources.dataset;
  const marks = useCaptureMarks(source, image ? frame.capture : null);
  return marks?.views.find((v) => v.camera === camera) ?? null;
}

/** The detections over `camera`'s frame: residuals ×`scale`, or the laser stripes. */
export function RenderedLayer({
  sources,
  camera,
  frame,
  laser,
  scale,
  width,
  height,
}: {
  sources: Sources;
  camera: string;
  frame: Frame;
  laser: boolean;
  scale: number;
  width: number;
  height: number;
}) {
  const view = useView(sources, camera, frame);
  if (!view) return null;
  const marks = laser ? stripeMarks(view) : detectionMarks(view, scale).marks;
  return (
    <div
      className="absolute inset-0 overflow-hidden"
      data-testid={`detections-${camera}`}
      data-found={laser ? view.stripe.length : view.detected.length}
      data-expected={laser ? view.stripeTruth.length : view.truth.length}
    >
      <Overlay width={width} height={height} primitives={marks} />
    </div>
  );
}

/** A labelled figure of a tile's header: the label quiet, the value as is, the meaning on hover. */
function Item({
  label,
  value,
  title,
  testId,
  className = "",
}: {
  label: string;
  value: string;
  title: string;
  testId: string;
  className?: string;
}) {
  return (
    <span className={`font-mono text-[11px] ${className}`} title={title} data-testid={testId}>
      <span className="font-sans text-fg-muted">{label}</span> {value}
    </span>
  );
}

/**
 * `camera`'s detections at the playhead's frame, three labelled figures (`found 137/257`,
 * `centre error 0.13 px`, `reprojection 0.10 px`), each with its meaning on hover.
 */
export function RenderedBadge({
  sources,
  camera,
  playhead,
  frameAt,
  laser,
  calibration,
}: {
  sources: Sources;
  camera: string;
  playhead: Playhead;
  frameAt: (camera: string, k: number) => Frame;
  laser: boolean;
  calibration: CameraRms | null;
}) {
  const k = usePlayhead(playhead);
  const frame = frameAt(camera, k);
  const view = useView(sources, camera, frame);
  // A calibration is of the dataset's images, not of a render of this pose.
  const cal = calibration && !(frame.kind === "image" && frame.preview) && (
    <Item
      label="reprojection"
      value={`${residual(calibration.rmsPx, 2)} px`}
      title={`The dataset's calibration of ${camera}: RMS distance of its ${calibration.points} detected points from where the calibrated model projects them. It can be smaller than the centre error, as a calibration absorbs part of a systematic offset.`}
      testId={`calibration-rms-${camera}`}
      className="text-fg-muted"
    />
  );
  if (!view) return cal;
  if (laser) {
    const check = view.stripeCheck;
    return (
      <>
        <Item
          label="stripe"
          value={`${view.stripe.length} px`}
          title="The extracted laser stripe: the pixels found in this frame (synthetic render)"
          testId={`detection-counts-${camera}`}
        />
        {check && check.matched > 0 && (
          <Item
            label="stripe error"
            value={`${residual(check.rms_px, 2)} px`}
            title="RMS distance of the extracted stripe from the analytic stripe, in this frame. A synthetic render, against the ground truth."
            testId={`detection-error-${camera}`}
            className="text-fg-muted"
          />
        )}
        {cal}
      </>
    );
  }
  const { stats } = detectionMarks(view, 1);
  return (
    <>
      <Item
        label="found"
        value={`${stats.found}/${stats.expected}`}
        title={`Markers detected, of the ${stats.expected} this camera has in view in this frame: ${stats.missed} missed, ${stats.stray} detected with no true marker in view.`}
        testId={`detection-counts-${camera}`}
        className={stats.stray > 0 ? "text-warn" : ""}
      />
      {stats.rmsPx !== null && (
        <Item
          label="centre error"
          value={`${residual(stats.rmsPx, 2)} px`}
          title="RMS distance of the detected marker centres from the ground truth, in this frame. A synthetic render, so it says nothing of real images; not the calibration's reprojection error."
          testId={`detection-error-${camera}`}
        />
      )}
      {cal}
    </>
  );
}
