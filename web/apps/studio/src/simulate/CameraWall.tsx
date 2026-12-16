/**
 * The Simulate workspace's camera wall: every camera of the cell at once, beside the 3-D view
 * and as large. Each tile shows the dataset's rendered image at the timeline's capture when
 * there is one (the Blender render), else the live preview (the shared renderer, a real-time
 * approximation); over it the projected truth, the laser stripes and the detector's points, as
 * toggled here for every camera, and the Reflections overlay (`glare/`): where each camera sees
 * the light mirrored in the target's cover. A click on a camera's name shows it alone.
 */

import type { ObservedView } from "@etendue/wasm";
import type { MeasurePrimitive } from "@vitavision/stage2d";
import type { FrameTreeRuntime } from "@vitavision/three";
import { SegmentedControl, ToggleChip } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import { fileUrl } from "../io/tauri";
import type { DetectedPoints } from "../kernel/detections";
import type { Baked } from "../kernel/etendue";
import type { Dataset } from "../kernel/native";
import type { PoseSource } from "../kernel/posed";
import { lighting, useLighting } from "../lighting/store";
import { CameraGrid } from "../panels/CameraGrid";
import { GlareStrip } from "./glare/GlareStrip";
import { glareStore, useGlareState } from "./glare/store";
import { useGlare } from "./glare/useGlare";

/** The dataset image of `camera` at capture `capture` in a target or a laser frame. */
export function datasetImagePath(output: string, camera: string, capture: string, laser: boolean): string {
  return `${output}/images/${camera}/${capture}${laser ? "_laser" : ""}.png`;
}

export function CameraWall({
  current,
  runtime,
  poses,
  playhead,
  dataset,
  detections,
  observedAt,
  residualsAt,
  controls,
  hint,
}: {
  current: Baked;
  runtime: FrameTreeRuntime | null;
  poses: PoseSource | null;
  playhead: Playhead;
  dataset: Dataset | null;
  detections: DetectedPoints | null;
  observedAt?: ((camera: string, k: number) => ObservedView | null) | undefined;
  residualsAt?: ((camera: string, k: number) => { marks: MeasurePrimitive[]; points: number } | null) | undefined;
  /** More controls for the wall's bar (what the views show of a calibration). */
  controls?: ReactNode;
  /** What the overlays mean, under the bar. */
  hint?: ReactNode;
}) {
  const scene = current.loaded.scene;
  const cameras = scene.cameras ?? [];
  const hasLasers = (scene.lasers ?? []).length > 0;
  const { frame, others } = useLighting();
  const laserFrame = hasLasers && frame === "laser";
  const [focus, setFocus] = useState<string | null>(null);
  // The image first: what the cameras see; the truth over it on demand.
  const [truth, setTruth] = useState(false);
  const [stripe, setStripe] = useState(false);
  const [detected, setDetected] = useState(true);
  const [rendered, setRendered] = useState(true);
  const overlays = useMemo(
    () => ({ truth, stripe, detections: detected && detections !== null }),
    [truth, stripe, detected, detections],
  );
  const samples = current.baked.samples;
  const renderedAt = useCallback(
    (camera: string, k: number): string | null => {
      const capture = samples[k]?.capture?.id;
      if (!dataset?.render?.cameras.includes(camera) || capture === undefined) return null;
      // Per run: a regenerated image has the same path, and the webview would show the cached one.
      return `${fileUrl(datasetImagePath(dataset.output, camera, capture, laserFrame))}?run=${dataset.run}`;
    },
    [samples, dataset, laserFrame],
  );
  const detectedAt = useCallback(
    (camera: string, k: number) => {
      const capture = samples[k]?.capture?.id;
      return capture === undefined ? null : (detections?.get(`${capture}/${camera}`) ?? null);
    },
    [samples, detections],
  );
  const hasImages = dataset?.render !== null && dataset?.render !== undefined;
  const reflections = useGlareState().on;
  const glareSubject = useGlare(current, poses, playhead);
  return (
    <section className="flex h-full min-h-0 min-w-0 flex-col" aria-label="Observations" data-testid="observations">
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-line px-2 py-1 text-xs">
        <span className="font-medium">Cameras</span>
        <span className="text-fg-muted" data-testid="camera-wall-count">
          {cameras.length}
        </span>
        {hasImages && (
          <SegmentedControl
            aria-label="Camera images"
            value={rendered ? "dataset" : "live"}
            options={[
              { value: "dataset", label: "Rendered" },
              { value: "live", label: "Live" },
            ]}
            onValueChange={(v) => setRendered(v === "dataset")}
          />
        )}
        {hasLasers && (
          <SegmentedControl
            aria-label="Frame"
            value={frame}
            options={[
              { value: "target", label: "Target frame" },
              { value: "laser", label: "Laser frame" },
            ]}
            onValueChange={(v) => (v === "target" || v === "laser") && lighting.set({ frame: v })}
          />
        )}
        {laserFrame && (
          <ToggleChip
            checked={others}
            onCheckedChange={(v) => lighting.set({ others: v })}
            title="The lasers fire one at a time: each camera records only its own laser's stripe. This draws the others' too, which no camera captures."
          >
            Other lasers (not captured)
          </ToggleChip>
        )}
        <ToggleChip
          checked={truth}
          onCheckedChange={setTruth}
          title="The targets' outlines and corners as the kernel projects them"
        >
          Truth
        </ToggleChip>
        {hasLasers && (
          <ToggleChip
            checked={stripe}
            onCheckedChange={setStripe}
            title="Each laser's stripe as the kernel projects it"
          >
            Stripe overlay
          </ToggleChip>
        )}
        {detections !== null && (
          <ToggleChip
            checked={detected}
            onCheckedChange={setDetected}
            title="What the detector found in the rendered images"
          >
            Detections
          </ToggleChip>
        )}
        <ToggleChip
          checked={reflections}
          onCheckedChange={(on) => glareStore.set({ on })}
          title="Where each camera sees the light mirrored in the target's cover, and the contrast the veil leaves (a geometric criterion)"
        >
          Reflections
        </ToggleChip>
        {controls}
        <span className="ml-auto text-[11px] text-fg-muted" data-testid="camera-wall-source">
          {hasImages && rendered
            ? "Blender render at captures, live between"
            : "Live preview · real-time approximation"}
        </span>
      </div>
      {reflections && <GlareStrip playhead={playhead} light={glareSubject} />}
      {hint && (truth || residualsAt) && <div className="shrink-0 px-2 py-1 text-xs text-fg-muted">{hint}</div>}
      <div className="min-h-0 flex-1">
        <CameraGrid
          session={current.session}
          runtime={runtime}
          poses={poses}
          cameras={cameras}
          targets={scene.targets ?? []}
          lasers={scene.lasers ?? []}
          playhead={playhead}
          renderedAt={renderedAt}
          focus={focus}
          onFocus={setFocus}
          overlays={overlays}
          showRendered={rendered}
          observedAt={observedAt}
          residualsAt={residualsAt}
          detectedAt={detectedAt}
        />
      </div>
    </section>
  );
}
