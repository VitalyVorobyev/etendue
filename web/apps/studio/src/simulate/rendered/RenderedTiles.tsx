/**
 * What the Rendered source draws in each tile of the camera wall: the detector's output over the
 * Blender frame (`RenderedLayer`), and the counts in the tile's header (`RenderedBadge`): points
 * found of those expected and their RMS from the truth, or in a laser frame the extracted
 * stripe's; and a calibration's reprojection RMS of the camera, when the dataset has one.
 */

import { type Playhead, usePlayhead } from "@vitavision/workbench";

import type { CameraRms } from "../../kernel/renderedDataset";
import { Overlay } from "../../panels/CameraView";
import { residual } from "../../units";
import { type Frame, detectionMarks, stripeMarks } from "./frames";
import { type RenderedSource, useCaptureMarks } from "./source";

function useView(source: RenderedSource, camera: string, frame: Frame) {
  const marks = useCaptureMarks(source, frame.kind === "image" ? frame.capture : null);
  return marks?.views.find((v) => v.camera === camera) ?? null;
}

/** The detections over `camera`'s frame: residuals ×`scale`, or the laser stripes. */
export function RenderedLayer({
  source,
  camera,
  frame,
  laser,
  scale,
  width,
  height,
}: {
  source: RenderedSource;
  camera: string;
  frame: Frame;
  laser: boolean;
  scale: number;
  width: number;
  height: number;
}) {
  const view = useView(source, camera, frame);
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

/** `camera`'s detection counts at the playhead's frame, and its calibration RMS. */
export function RenderedBadge({
  source,
  camera,
  playhead,
  frameAt,
  laser,
  calibration,
}: {
  source: RenderedSource;
  camera: string;
  playhead: Playhead;
  frameAt: (camera: string, k: number) => Frame;
  laser: boolean;
  calibration: CameraRms | null;
}) {
  const k = usePlayhead(playhead);
  const frame = frameAt(camera, k);
  const view = useView(source, camera, frame);
  const cal = calibration && (
    <span
      className="font-mono text-[11px] text-fg-muted"
      title={`The dataset's calibration: RMS reprojection error of ${calibration.points} points of ${camera}`}
      data-testid={`calibration-rms-${camera}`}
    >
      cal {residual(calibration.rmsPx, 2)} px
    </span>
  );
  if (!view) return cal;
  if (laser) {
    const check = view.stripeCheck;
    return (
      <>
        <span
          className="font-mono text-[11px]"
          title="The extracted stripe: pixels found, and their RMS distance from the analytic stripe (synthetic render)"
          data-testid={`detection-counts-${camera}`}
        >
          stripe {view.stripe.length} px{check && check.matched > 0 ? ` · ${residual(check.rms_px, 2)} px` : ""}
        </span>
        {cal}
      </>
    );
  }
  const { stats } = detectionMarks(view, 1);
  return (
    <>
      <span
        className={stats.stray > 0 ? "font-mono text-[11px] text-warn" : "font-mono text-[11px]"}
        title={`Detected ${stats.found} of the ${stats.expected} points the camera sees; ${stats.missed} missed, ${stats.stray} with no true point in view. RMS distance of the matched points from the truth (synthetic render: says nothing of real images).`}
        data-testid={`detection-counts-${camera}`}
      >
        {stats.found}/{stats.expected}
        {stats.rmsPx !== null ? ` · ${residual(stats.rmsPx, 2)} px` : ""}
      </span>
      {cal}
    </>
  );
}
