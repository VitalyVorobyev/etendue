/**
 * The View fold of the Simulate controls panel: what the camera wall shows. The image source
 * (live preview or the rendered frames), the frame kind, the overlays, and what the views show of
 * a calibration; with what the rendered frames were made with, and what the overlays mean.
 */

import { Button, SegmentedControl, ToggleChip } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import type { ReactNode } from "react";

import { isTauri } from "../../io/tauri";
import { lighting, useLighting } from "../../lighting/store";
import { RowLabel, Rows } from "../../panels/controls/Fold";
import { glareStore, useGlareState } from "../glare/store";
import { RenderedFacts } from "../rendered/RenderedFacts";
import { useWall, useWallFacts, wallStore } from "../wallStore";

export interface ViewExtras {
  /** More controls: what the views show of a calibration. */
  controls?: ReactNode;
  /** What the overlays mean, shown with the truth or a calibration's residuals. */
  hint?: ReactNode;
  /** Whether the views show a calibration's residuals. */
  residuals?: boolean;
  /** Why the kernel could not observe the captures. */
  error?: ReactNode;
  /** Open the cell's dataset on disk again (after an edit dropped it), when it has one. */
  onOpenDataset?: (() => void) | null;
}

export function ViewControls({
  hasLasers,
  playhead,
  extras,
}: {
  hasLasers: boolean;
  playhead: Playhead;
  extras: ViewExtras;
}) {
  const { frame, others } = useLighting();
  const laserFrame = hasLasers && frame === "laser";
  const { truth, stripe, detected } = useWall();
  const facts = useWallFacts();
  const { rendering, readable, detector } = facts;
  const reflections = useGlareState().on;
  const native = isTauri();
  return (
    <div className="flex min-w-0 flex-col gap-2 text-xs">
      {extras.error}
      <Rows>
        <RowLabel>Images</RowLabel>
        <span
          className="flex min-w-0 flex-wrap items-center gap-1"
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
            onValueChange={(v) => wallStore.set({ preferRendered: v === "rendered" })}
          />
        </span>
        {hasLasers && (
          <>
            <RowLabel>Frame</RowLabel>
            <span className="min-w-0">
              <SegmentedControl
                aria-label="Frame"
                value={frame}
                options={[
                  { value: "target", label: "Target frame" },
                  { value: "laser", label: "Laser frame" },
                ]}
                onValueChange={(v) => (v === "target" || v === "laser") && lighting.set({ frame: v })}
              />
            </span>
          </>
        )}
      </Rows>
      {!facts.hasSource && extras.onOpenDataset && (
        <Button size="sm" variant="ghost" onClick={extras.onOpenDataset}>
          Open the cell's rendered dataset
        </Button>
      )}
      <div className="flex flex-wrap items-center gap-1.5">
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
          onCheckedChange={(truth) => wallStore.set({ truth })}
          title="The targets' outlines and corners as the kernel projects them"
        >
          Truth
        </ToggleChip>
        {hasLasers && (
          <ToggleChip
            checked={stripe}
            onCheckedChange={(stripe) => wallStore.set({ stripe })}
            title="Each laser's stripe as the kernel projects it"
          >
            Stripe overlay
          </ToggleChip>
        )}
        {rendering && detector && (
          <ToggleChip
            checked={detected}
            onCheckedChange={(detected) => wallStore.set({ detected })}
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
      </div>
      {extras.controls}
      {rendering && <RenderedFacts index={facts.index} pose={facts.pose} playhead={playhead} laser={laserFrame} />}
      {extras.hint && (truth || extras.residuals) && (
        <p className="text-xs text-fg-muted" data-testid="camera-wall-hint">
          {extras.hint}
        </p>
      )}
    </div>
  );
}
