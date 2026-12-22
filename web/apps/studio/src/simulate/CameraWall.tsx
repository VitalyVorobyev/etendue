/**
 * The camera wall: every camera of the cell at once, beside the 3-D view
 * and larger. Its source is the live preview (the shared renderer, a real-time approximation)
 * or, with a rendered dataset (the desktop app), the dataset's Blender frames (`rendered/`): each
 * tile shows the capture nearest the playhead, with the detector's output over it against the
 * truth. Over either go the projected truth, the laser stripes, and the Reflections overlay
 * (`glare/`): where each camera sees the light mirrored in the target's cover. A click on a
 * camera's name shows it alone.
 *
 * The wall holds the images and one line over them (the capture, the source, the residual
 * magnification); what they show is set in the controls panel (`SimulatePanel`), through
 * `wallStore`, and what the wall finds is published to it in `wallFacts`.
 */

import type { ObservedView } from "@etendue/wasm";
import type { MeasurePrimitive } from "@vitavision/stage2d";
import type { FrameTreeRuntime } from "@vitavision/three";
import { Badge } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { useCallback, useEffect, useMemo } from "react";

import { fileUrl } from "../io/tauri";
import type { Baked } from "../kernel/etendue";
import type { Dataset } from "../kernel/native";
import type { PoseSource } from "../kernel/posed";
import { useLighting } from "../lighting/store";
import { CameraGrid } from "../panels/CameraGrid";
import type { DatasetRunner } from "../state/datasetRun";
import { AttemptStrip } from "./rendered/AttemptStrip";
import { CompareAttempts } from "./rendered/CompareAttempts";
import { useAttempts } from "./rendered/useAttempts";
import { useGlare } from "./glare/useGlare";
import { useLightField } from "./light/useLightField";
import { type Frame, bakedCaptures, frameAt as frameOf, poseFrameAt } from "./rendered/frames";
import { PREVIEW_CAPTURE, sameJoints } from "./rendered/preview";
import { RenderedBar } from "./rendered/RenderedBar";
import { RenderedBadge, RenderedLayer } from "./rendered/RenderedTiles";
import { useRenderedIndex, useRenderedSource } from "./rendered/source";
import { NO_FACTS, useWall, wallFacts, wallStore } from "./wallStore";

export function CameraWall({
  current,
  runtime,
  poses,
  playhead,
  dataset,
  observedAt,
  residualsAt,
  datasetFailure = null,
  runner = null,
  generation = 0,
}: {
  current: Baked;
  runtime: FrameTreeRuntime | null;
  poses: PoseSource | null;
  playhead: Playhead;
  dataset: Dataset | null;
  observedAt?: ((camera: string, k: number) => ObservedView | null) | undefined;
  residualsAt?: ((camera: string, k: number) => { marks: MeasurePrimitive[]; points: number } | null) | undefined;
  /** Why the cell's dataset on disk did not open. */
  datasetFailure?: string | null;
  /** Whose attempts at the cell's image show, each while the playhead is at its pose; null for none. */
  runner?: DatasetRunner | null;
  /** The studio's generation: an attempt of an earlier one is of the cell before a change. */
  generation?: number;
}) {
  const scene = current.loaded.scene;
  const cameras = useMemo(() => scene.cameras ?? [], [scene]);
  const hasLasers = (scene.lasers ?? []).length > 0;
  const { frame } = useLighting();
  const laserFrame = hasLasers && frame === "laser";
  const { focus, truth, stripe, detected, preferRendered, scale } = useWall();
  const setFocus = useCallback((focus: string | null) => wallStore.set({ focus }), []);
  const overlays = useMemo(() => ({ truth, stripe }), [truth, stripe]);

  const source = useRenderedSource(dataset);
  const { index, error } = useRenderedIndex(source);
  const { attempts, preview, pair } = useAttempts(runner, current.loaded.origin ?? `label:${current.loaded.label}`);
  const poseSource = preview?.source ?? null;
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
        ? preview !== null && preview.cameras.length > 0 && !preview.cameras.includes(camera)
          ? { kind: "none", reason: `Attempt ${preview.n} rendered ${preview.cameras.join(", ")} only`, k }
          : poseFrameAt(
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
    [index, source, poseIndex, poseSource, preview, atPose, captures, samples, laserFrame, poses, runtime],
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
  // Compared: the camera shown alone, else the first both rendered.
  const inBoth = (id: string) => pair?.every((a) => a.cameras.length === 0 || a.cameras.includes(id)) ?? false;
  const compareCamera = cameras.find((c) => c.id === focus) ?? cameras.find((c) => inBoth(c.id)) ?? cameras[0];
  const glareLight = useGlare(current, poses, playhead);
  useLightField(current, poses, playhead);
  const pose = useMemo(() => (poseIndex ? { index: poseIndex, at: atPose } : null), [poseIndex, atPose]);
  // What the controls panel needs of what the wall found.
  useEffect(() => {
    wallFacts.set({ hasSource: source !== null, readable, rendering, detector, index, pose, glareLight });
  }, [source, readable, rendering, detector, index, pose, glareLight]);
  useEffect(() => () => wallFacts.set(NO_FACTS), []);
  return (
    <section className="flex h-full min-h-0 min-w-0 flex-col" aria-label="Observations" data-testid="observations">
      <div className="flex h-8 shrink-0 items-center gap-3 overflow-hidden border-b border-line px-2 text-[11px] text-fg-muted">
        <span className="shrink-0">
          <span className="font-medium text-fg">Cameras</span>{" "}
          <span data-testid="camera-wall-count">{cameras.length}</span>
        </span>
        {rendering && (
          <RenderedBar
            index={index}
            pose={pose}
            captures={captures}
            playhead={playhead}
            laser={laserFrame}
            scale={scale}
            onScale={(scale) => wallStore.set({ scale })}
          />
        )}
        {rendering && preview !== null && preview.generation !== generation && (
          <Badge tone="warning">
            <span
              data-testid="attempt-stale"
              title="The cell was edited after this image was made: render again to see the change"
            >
              before your last change
            </span>
          </Badge>
        )}
        <span className="ml-auto min-w-0 shrink truncate" data-testid="camera-wall-source">
          {rendering
            ? "Blender render (synthetic)"
            : (error ?? datasetFailure) !== null
              ? `The dataset did not read: ${error ?? datasetFailure}`
              : "Live preview · real-time approximation"}
        </span>
      </div>
      <div className="min-h-0 flex-1">
        {pair !== null && compareCamera !== undefined ? (
          <CompareAttempts pair={pair} camera={compareCamera} laser={laserFrame} detected={detected} scale={scale} />
        ) : (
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
        )}
      </div>
      {runner !== null && attempts.length > 0 && (
        <AttemptStrip
          attempts={attempts}
          shown={preview?.n ?? null}
          compared={pair?.[1].n ?? null}
          generation={generation}
          onShow={(n) => {
            const at = attempts.find((a) => a.n === n);
            const k = at ? samples.findIndex((s) => sameJoints(s.joint_positions, at.joints)) : -1;
            if (k >= 0) playhead.set(k);
            wallStore.set({ preferRendered: true });
            runner.show(n);
          }}
          onCompare={runner.compare}
        />
      )}
    </section>
  );
}
