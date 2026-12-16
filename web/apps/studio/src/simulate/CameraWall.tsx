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
import type { Preview } from "../state/datasetRun";
import { GlareStrip } from "./glare/GlareStrip";
import { glareStore, useGlareState } from "./glare/store";
import { useGlare } from "./glare/useGlare";
import { type Frame, bakedCaptures, frameAt as frameOf, poseFrameAt } from "./rendered/frames";
import { PREVIEW_CAPTURE, sameJoints } from "./rendered/preview";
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
  preview = null,
  renderPose = null,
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
  /** The last render of one pose, shown while the playhead is at its pose. */
  preview?: Preview | null;
  /** The "Render this pose" controls, under the bar when asked for; null without them. */
  renderPose?: ReactNode;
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
  const [posing, setPosing] = useState(false);
  const overlays = useMemo(() => ({ truth, stripe }), [truth, stripe]);

  const source = useRenderedSource(dataset);
  const { index, error } = useRenderedIndex(source);
  const poseSource = useRenderedSource(preview?.dataset ?? null);
  const poseIndex = useRenderedIndex(poseSource).index;
  const sources = useMemo(() => ({ dataset: source, preview: poseSource }), [source, poseSource]);
  const samples = current.baked.samples;
  const captures = useMemo(() => bakedCaptures(samples), [samples]);
  const poseJoints = preview?.joints ?? null;
  const atPose = useCallback(
    (k: number) =>
      poseIndex !== null && poseJoints !== null && sameJoints(samples[k]?.joint_positions ?? [], poseJoints),
    [poseIndex, poseJoints, samples],
  );
  const readable = (source !== null && index !== null) || poseIndex !== null;
  const rendering = preferRendered && readable;
  const frameAt = useCallback(
    (camera: string, k: number): Frame =>
      poseIndex !== null && poseSource !== null && atPose(k)
        ? poseFrameAt(
            poseIndex,
            PREVIEW_CAPTURE,
            camera,
            k,
            laserFrame,
            (path) => `${fileUrl(`${poseIndex.output}/${path}`)}?run=${encodeURIComponent(poseSource.run)}`,
          )
        : index === null || source === null
          ? { kind: "none", reason: "No rendered dataset: the playhead is not at the rendered pose", k: null }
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
    [index, source, poseIndex, poseSource, atPose, captures, samples, laserFrame, poses, runtime],
  );
  const sizes = useMemo(() => new Map(cameras.map((c) => [c.id, c.resolution])), [cameras]);
  const rendered = useMemo(
    () =>
      rendering
        ? {
            frameAt,
            layer: (camera: string, f: Frame) => {
              const size = sizes.get(camera);
              return detected && f.kind === "image" && size ? (
                <RenderedLayer
                  sources={sources}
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
    [rendering, sources, frameAt, sizes, detected, laserFrame, scale],
  );
  const badge = useMemo(
    () =>
      rendering
        ? (camera: string) => (
            <RenderedBadge
              sources={sources}
              camera={camera}
              playhead={playhead}
              frameAt={frameAt}
              laser={laserFrame}
              calibration={detected ? (index?.calibration.find((c) => c.camera === camera) ?? null) : null}
            />
          )
        : undefined,
    [rendering, sources, index, playhead, frameAt, laserFrame, detected],
  );
  const detector = [index, poseIndex].some(
    (i) => i !== null && (laserFrame ? i.stripeMethod !== null : i.detector !== null),
  );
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
              : !readable
                ? "No rendered dataset for this cell: generate one (Dataset), or render this pose, to see Blender frames."
                : undefined
          }
        >
          <SegmentedControl
            aria-label="Camera images"
            value={rendering ? "rendered" : "live"}
            disabled={!readable}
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
        {renderPose !== null && (
          <ToggleChip
            checked={posing}
            onCheckedChange={setPosing}
            disabled={!native}
            title={
              native
                ? "Render the playhead's pose with Blender (photometric, every camera, target and laser frames), and detect in it"
                : "Rendering is the desktop app's: it runs Blender."
            }
          >
            Render this pose…
          </ToggleChip>
        )}
        {controls}
        <span className="ml-auto text-[11px] text-fg-muted" data-testid="camera-wall-source">
          {rendering
            ? "Blender render (synthetic)"
            : (error ?? datasetFailure) !== null
              ? `The dataset did not read: ${error ?? datasetFailure}`
              : "Live preview · real-time approximation"}
        </span>
      </div>
      {posing && renderPose}
      {rendering && (
        <RenderedBar
          index={index}
          pose={poseIndex ? { index: poseIndex, at: atPose } : null}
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
