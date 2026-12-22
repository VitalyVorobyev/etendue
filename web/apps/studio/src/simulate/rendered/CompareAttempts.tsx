/**
 * Two attempts at one camera's image side by side, with the detections over each: zooming or
 * panning one moves the other.
 */

import type { CameraSpec } from "@etendue/wasm";
import { ImageStage, type StageView } from "@vitavision/stage2d";
import { useState } from "react";

import { fileUrl } from "../../io/tauri";
import { type Attempt, differing } from "../../state/attempts";
import { foundText, settingsText } from "./AttemptStrip";
import { imagePath } from "./frames";
import { PREVIEW_CAPTURE } from "./preview";
import { RenderedLayer } from "./RenderedTiles";
import { useRenderedIndex } from "./source";

/** The URL of `attempt`'s image of `camera`. */
export function attemptUrl(attempt: Attempt, camera: string, laser: boolean): string {
  const path = `${attempt.dataset.output}/${imagePath(camera, PREVIEW_CAPTURE, laser)}`;
  return `${fileUrl(path)}?run=${encodeURIComponent(attempt.dataset.run)}`;
}

function Pane({
  attempt,
  differs,
  camera,
  laser,
  detected,
  scale,
  view,
  onView,
}: {
  attempt: Attempt;
  /** The names of the settings the two attempts differ in. */
  differs: readonly string[];
  camera: CameraSpec;
  laser: boolean;
  detected: boolean;
  scale: number;
  view: StageView | null;
  onView: (view: StageView) => void;
}) {
  const [width, height] = camera.resolution;
  const { index } = useRenderedIndex(attempt.source);
  const images = index?.images.find((c) => c.camera === camera.id);
  const has = (laser ? images?.laser : images?.target)?.includes(PREVIEW_CAPTURE) ?? false;
  const url = attemptUrl(attempt, camera.id, laser);
  return (
    <figure className="flex min-h-0 min-w-0 flex-col" data-testid={`compare-${attempt.n}`}>
      <figcaption className="flex min-w-0 flex-col px-1 py-0.5 text-[11px]" title={settingsText(attempt)}>
        <span className="truncate font-mono text-fg">
          {attempt.n}. {foundText(attempt, camera.id)}
        </span>
        <span className="truncate text-fg-muted">
          {differs.length === 0
            ? "the same settings"
            : differs.map((k) => `${k} ${attempt.settings[k] ?? "none"}`).join(" · ")}
        </span>
      </figcaption>
      {has ? (
        <ImageStage
          image={{ width, height }}
          view={view}
          onView={onView}
          label={`${camera.id}, attempt ${attempt.n}`}
          className="min-h-0 flex-1"
        >
          <img
            src={url}
            alt={`${camera.id}, attempt ${attempt.n}`}
            className="absolute inset-0 h-full w-full"
            style={{ imageRendering: "pixelated" }}
            draggable={false}
          />
          {detected && (
            <RenderedLayer
              sources={{ dataset: null, preview: attempt.source }}
              camera={camera.id}
              frame={{ kind: "image", capture: PREVIEW_CAPTURE, k: 0, dt: 0, url, preview: true }}
              laser={laser}
              scale={scale}
              width={width}
              height={height}
            />
          )}
        </ImageStage>
      ) : (
        <span className="flex flex-1 items-center justify-center text-xs text-fg-muted">
          {camera.id} was not rendered in this attempt.
        </span>
      )}
    </figure>
  );
}

export function CompareAttempts({
  pair,
  camera,
  laser,
  detected,
  scale,
}: {
  pair: readonly [Attempt, Attempt];
  camera: CameraSpec;
  laser: boolean;
  detected: boolean;
  scale: number;
}) {
  const [view, setView] = useState<StageView | null>(null);
  // The earlier attempt on the left, whichever of them is the one shown.
  const [left, right] = pair[0].n < pair[1].n ? pair : [pair[1], pair[0]];
  const differs = differing(left.settings, right.settings);
  return (
    <div className="grid h-full min-h-0 grid-cols-2 gap-1 p-1" data-testid="compare">
      {[left, right].map((attempt) => (
        <Pane
          differs={differs}
          key={attempt.n}
          attempt={attempt}
          camera={camera}
          laser={laser}
          detected={detected}
          scale={scale}
          view={view}
          onView={setView}
        />
      ))}
    </div>
  );
}
