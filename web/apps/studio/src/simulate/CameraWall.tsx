/**
 * The Simulate workspace's camera wall: every camera of the cell at once, beside the 3-D view
 * and as large. Its source is the live preview (the shared renderer, a real-time approximation)
 * or, with a rendered dataset (the desktop app), the dataset's Blender frames (`rendered/`): each
 * tile shows the capture nearest the playhead, with the detector's output over it against the
 * truth. Over either go the projected truth, the laser stripes, and the Reflections overlay
 * (`glare/`): where each camera sees the light mirrored in the target's cover. A click on a
 * camera's name shows it alone.
 */

import type { ObservedView } from "@etendue/wasm";
import type { MeasurePrimitive } from "@vitavision/stage2d";
import type { FrameTreeRuntime } from "@vitavision/three";
import { Button, SegmentedControl, ToggleChip } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import { fileUrl, isTauri } from "../io/tauri";
import type { Baked } from "../kernel/etendue";
import type { Dataset } from "../kernel/native";
import type { PoseSource } from "../kernel/posed";
import { lighting, useLighting } from "../lighting/store";
import { CameraGrid } from "../panels/CameraGrid";
import { GlareStrip } from "./glare/GlareStrip";
import { glareStore, useGlareState } from "./glare/store";
import { useGlare } from "./glare/useGlare";
import { type Frame, bakedCaptures, frameAt as frameOf } from "./rendered/frames";
import { RenderedBar } from "./rendered/RenderedBar";
import { RenderedBadge, RenderedLayer } from "./rendered/RenderedTiles";
import { useRenderedIndex, useRenderedSource } from "./rendered/source";

export function CameraWall({
  current,
  runtime,
  poses,
  playhead,
  dataset,
  observedAt,
  residualsAt,
  controls,
  hint,
  onOpenDataset = null,
  datasetFailure = null,
}: {
  current: Baked;
  runtime: FrameTreeRuntime | null;
  poses: PoseSource | null;
  playhead: Playhead;
  dataset: Dataset | null;
  observedAt?: ((camera: string, k: number) => ObservedView | null) | undefined;
  residualsAt?: ((camera: string, k: number) => { marks: MeasurePrimitive[]; points: number } | null) | undefined;
  /** More controls for the wall's bar (what the views show of a calibration). */
  controls?: ReactNode;
  /** What the overlays mean, under the bar. */
  hint?: ReactNode;
  /** Open the cell's dataset on disk again (after an edit dropped it), when it has one. */
  onOpenDataset?: (() => void) | null;
  /** Why the cell's dataset on disk did not open. */
  datasetFailure?: string | null;
}) {
  const scene = current.loaded.scene;
  const cameras = useMemo(() => scene.cameras ?? [], [scene]);
  const hasLasers = (scene.lasers ?? []).length > 0;
  const { frame, others } = useLighting();
  const laserFrame = hasLasers && frame === "laser";
  const [focus, setFocus] = useState<string | null>(null);
  // The image first: what the cameras see; the truth over it on demand.
  const [truth, setTruth] = useState(false);
  const [stripe, setStripe] = useState(false);
  const [detected, setDetected] = useState(true);
  const [preferRendered, setPreferRendered] = useState(true);
  const [scale, setScale] = useState(50);
  const overlays = useMemo(() => ({ truth, stripe }), [truth, stripe]);

  const source = useRenderedSource(dataset);
  const { index, error } = useRenderedIndex(source);
  const samples = current.baked.samples;
  const captures = useMemo(() => bakedCaptures(samples), [samples]);
  const rendering = preferRendered && source !== null && index !== null;
  const frameAt = useCallback(
    (camera: string, k: number): Frame =>
      index === null || source === null
        ? { kind: "none", reason: "The dataset is being read", k: null }
        : frameOf(
            index,
            captures,
            samples,
            camera,
            k,
            laserFrame,
            (at) => (poses ?? runtime)?.pose(index.target, at),
            // Per reading: a regenerated image has the same path, and the webview would show the cached one.
            (path) => `${fileUrl(`${index.output}/${path}`)}?run=${encodeURIComponent(source.run)}`,
          ),
    [index, source, captures, samples, laserFrame, poses, runtime],
  );
  const sizes = useMemo(() => new Map(cameras.map((c) => [c.id, c.resolution])), [cameras]);
  const rendered = useMemo(
    () =>
      rendering && source
        ? {
            frameAt,
            layer: (camera: string, f: Frame) => {
              const size = sizes.get(camera);
              return detected && f.kind === "image" && size ? (
                <RenderedLayer
                  source={source}
                  camera={camera}
                  frame={f}
                  laser={laserFrame}
                  scale={scale}
                  width={size[0]}
                  height={size[1]}
                />
              ) : null;
            },
          }
        : undefined,
    [rendering, source, frameAt, sizes, detected, laserFrame, scale],
  );
  const badge = useMemo(
    () =>
      rendering && source && index
        ? (camera: string) => (
            <RenderedBadge
              source={source}
              camera={camera}
              playhead={playhead}
              frameAt={frameAt}
              laser={laserFrame}
              calibration={detected ? (index.calibration.find((c) => c.camera === camera) ?? null) : null}
            />
          )
        : undefined,
    [rendering, source, index, playhead, frameAt, laserFrame, detected],
  );
  const detector = index !== null && (laserFrame ? index.stripeMethod !== null : index.detector !== null);
  const native = isTauri();
  const reflections = useGlareState().on;
  const glareSubject = useGlare(current, poses, playhead);
  return (
    <section className="flex h-full min-h-0 min-w-0 flex-col" aria-label="Observations" data-testid="observations">
      <div className="flex shrink-0 flex-wrap items-center gap-2 border-b border-line px-2 py-1 text-xs">
        <span className="font-medium">Cameras</span>
        <span className="text-fg-muted" data-testid="camera-wall-count">
          {cameras.length}
        </span>
        <span
          data-testid="camera-wall-images"
          title={
            !native
              ? "Rendered frames are the desktop app's: it reads a dataset's Blender images from disk."
              : source === null
                ? "No rendered dataset for this cell: generate one (Dataset) to see its Blender frames."
                : undefined
          }
        >
          <SegmentedControl
            aria-label="Camera images"
            value={rendering ? "rendered" : "live"}
            disabled={source === null || index === null}
            options={[
              { value: "live", label: "Live preview" },
              { value: "rendered", label: "Rendered" },
            ]}
            onValueChange={(v) => setPreferRendered(v === "rendered")}
          />
        </span>
        {source === null && onOpenDataset && (
          <Button size="sm" variant="ghost" onClick={onOpenDataset}>
            Open the cell's rendered dataset
          </Button>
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
        {laserFrame && !rendering && (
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
        {rendering && detector && (
          <ToggleChip
            checked={detected}
            onCheckedChange={setDetected}
            title={
              laserFrame
                ? "The stripe extracted from each laser frame (dots) against the analytic stripe"
                : "The detector's points (dots) against the truth (crosses): each residual a segment, magnified; a missed true point a ring"
            }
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
          {rendering
            ? "Blender render (synthetic) at the nearest capture"
            : (error ?? datasetFailure) !== null
              ? `The dataset did not read: ${error ?? datasetFailure}`
              : "Live preview · real-time approximation"}
        </span>
      </div>
      {rendering && index && (
        <RenderedBar
          index={index}
          captures={captures}
          playhead={playhead}
          laser={laserFrame}
          scale={scale}
          onScale={setScale}
        />
      )}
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
          focus={focus}
          onFocus={setFocus}
          overlays={overlays}
          observedAt={observedAt}
          residualsAt={residualsAt}
          rendered={rendered}
          badge={badge}
        />
      </div>
    </section>
  );
}
