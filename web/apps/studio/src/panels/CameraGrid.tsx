import type { CameraSpec, EtendueScene, LaserSpec, ObservedView, TargetSpec } from "@etendue/wasm";
import type { MeasurePrimitive } from "@vitavision/stage2d";
import type { FrameTreeRuntime } from "@vitavision/three";
import { Button, Empty } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { LayoutGrid, Maximize2 } from "lucide-react";
import { type ComponentProps, type ReactNode, type RefObject, useEffect, useRef, useState } from "react";

import type { PoseSource } from "../kernel/posed";
import { GlareBadge } from "../simulate/glare/TileGlare";
import { LightBadge } from "../simulate/light/LightBadge";
import { setWallHover } from "../simulate/wallHover";
import { WALL_GAP, chromeOf, fitGrid, tileImage, toggleFocus } from "../simulate/wallLayout";
import { CameraView } from "./CameraView";
import { countRender } from "../state/renders";

/** The size of `ref`'s element, measured as it changes. */
function useBox(ref: RefObject<HTMLElement | null>): { width: number; height: number } | null {
  const [box, setBox] = useState<{ width: number; height: number } | null>(null);
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver((entries) => {
      const r = entries.at(-1)?.contentRect;
      if (r)
        setBox((b) => (b && b.width === r.width && b.height === r.height ? b : { width: r.width, height: r.height }));
    });
    observer.observe(el);
    return () => observer.disconnect();
  }, [ref]);
  return box;
}

/**
 * Every camera's image at the playhead, side by side, or one of them alone: a click on a
 * camera's name shows it alone, another shows them all again. The tiles are arranged to be as
 * large as the space allows (`fitGrid`), each with its image size; what they overlay is the
 * caller's (`overlays`, for a whole wall) or each view's own.
 */
export function CameraGrid({
  session,
  runtime,
  poses,
  cameras,
  targets,
  lasers,
  playhead,
  renderedAt,
  focus,
  onFocus,
  overlays,
  showRendered,
  observedAt,
  residualsAt,
  rendered,
  badge,
}: {
  session: EtendueScene;
  runtime: FrameTreeRuntime | null;
  /** Where poses are read: `runtime`, or it with an edit in progress drawn over it. */
  poses?: PoseSource | null | undefined;
  cameras: readonly CameraSpec[];
  targets: readonly TargetSpec[];
  lasers: readonly LaserSpec[];
  playhead: Playhead;
  renderedAt?: ((camera: string, k: number) => string | null) | undefined;
  /** The camera shown alone, or `null` for all. */
  focus: string | null;
  onFocus: (camera: string | null) => void;
  overlays?: { truth: boolean; stripe: boolean } | undefined;
  showRendered?: boolean | undefined;
  observedAt?: ((camera: string, k: number) => ObservedView | null) | undefined;
  residualsAt?: ((camera: string, k: number) => { marks: MeasurePrimitive[]; points: number } | null) | undefined;
  /** A wall's rendered source, drawn in every tile (`CameraView`'s `rendered`). */
  rendered?: ComponentProps<typeof CameraView>["rendered"];
  /** What a tile's header shows beside the camera's name (its detections, say). */
  badge?: ((camera: string) => ReactNode) | undefined;
}) {
  countRender("CameraGrid");
  const [hover, setHover] = useState<string | null>(null);
  const ref = useRef<HTMLDivElement>(null);
  const box = useBox(ref);
  const shown = focus !== null && cameras.some((c) => c.id === focus) ? cameras.filter((c) => c.id === focus) : cameras;
  const first = shown[0];
  const aspect = first ? first.resolution[0] / first.resolution[1] : 4 / 3;
  // Past two cameras (a wall) each name is drawn over its image, so the images take the pane.
  const wall = shown.length > 2;
  const chrome = chromeOf(shown.length);
  const { cols, rows } = fitGrid(shown.length, box, aspect, chrome.height);
  // Each image as large as its cell allows at its aspect: the tile fits the image, no bars.
  const image = tileImage(box, cols, rows, aspect, WALL_GAP, chrome);
  if (cameras.length === 0) return <Empty>The scene has no cameras.</Empty>;
  return (
    <div
      ref={ref}
      className="grid h-full min-h-0 content-center justify-center gap-1 p-1"
      style={
        image
          ? {
              gridTemplateColumns: `repeat(${cols}, ${image.width + chrome.width}px)`,
              gridTemplateRows: `repeat(${rows}, ${image.height + chrome.height}px)`,
            }
          : {
              gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`,
              gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))`,
            }
      }
      data-testid="camera-grid"
      data-cols={cols}
      data-rows={rows}
    >
      {runtime &&
        shown.map((camera) => (
          <section
            key={camera.id}
            aria-label={camera.id}
            className="relative flex min-h-0 min-w-0 flex-col overflow-hidden rounded-md border border-line bg-surface"
            onPointerEnter={() => {
              setHover(camera.id);
              setWallHover(camera.id);
            }}
            onPointerLeave={() => {
              setHover(null);
              setWallHover(null);
            }}
          >
            <header
              className={
                wall
                  ? "absolute inset-x-0 top-0 z-10 flex h-7 items-center gap-2 bg-surface/75 px-2"
                  : "flex h-[33px] shrink-0 items-center gap-2 border-b border-line px-2"
              }
            >
              {cameras.length > 1 ? (
                <button
                  type="button"
                  className={`${badge ? "shrink-0" : "flex-1 truncate"} text-left font-mono text-xs hover:text-signal`}
                  title={`${camera.id}, ${camera.resolution[0]}×${camera.resolution[1]} px. ${
                    focus === null ? "Show this camera alone" : "Show every camera"
                  }`}
                  onClick={() => onFocus(toggleFocus(focus, camera.id))}
                >
                  {camera.id}
                </button>
              ) : (
                <span
                  className={`${badge ? "shrink-0" : "flex-1 truncate"} font-mono text-xs`}
                  title={`${camera.id}, ${camera.resolution[0]}×${camera.resolution[1]} px`}
                >
                  {camera.id}
                </span>
              )}
              {badge && (
                <span className="flex min-w-0 flex-1 items-center gap-2 overflow-hidden whitespace-nowrap">
                  {badge(camera.id)}
                </span>
              )}
              <LightBadge camera={camera.id} quiet={badge !== undefined} />
              <GlareBadge camera={camera.id} />
              {!(wall && badge) && (
                <span className="font-mono text-[11px] text-fg-muted" data-testid={`image-size-${camera.id}`}>
                  {camera.resolution[0]}×{camera.resolution[1]}
                </span>
              )}
              {cameras.length > 1 && (hover === camera.id || focus !== null) && (
                <Button
                  variant="ghost"
                  size="sm"
                  icon={focus === null ? <Maximize2 className="size-3.5" /> : <LayoutGrid className="size-3.5" />}
                  aria-label={focus === null ? `Show ${camera.id} alone` : "Show every camera"}
                  onClick={() => onFocus(toggleFocus(focus, camera.id))}
                />
              )}
            </header>
            <div className="min-h-0 flex-1 overflow-hidden bg-canvas">
              <CameraView
                session={session}
                runtime={runtime}
                poses={poses ?? runtime}
                camera={camera}
                targets={targets}
                lasers={lasers}
                playhead={playhead}
                renderedAt={renderedAt}
                overlays={overlays}
                showRendered={showRendered}
                observedAt={observedAt}
                residualsAt={residualsAt}
                rendered={rendered}
                compact={shown.length > 2}
              />
            </div>
          </section>
        ))}
    </div>
  );
}
