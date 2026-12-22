/**
 * The controls panel of the camera wall: what the wall shows (View) and, in the Cell workspace, how
 * its image is made: the render of the playhead's pose (Render), how the target is found in it
 * (Detector), each camera's blur (Blur) and the
 * predicted figures; in Evaluate the dataset (Dataset), its detections against the truth
 * (Results) and its calibration (Calibrate). The Reflections summary goes with the results of
 * either. Each a fold whose open state is remembered (`panel/folds.ts`); a fold's content is
 * mounted only while it is open (its state lives in stores), but Calibrate's, which keeps an
 * edited procedure, stays.
 *
 * In a browser the desktop app's parts are absent: no pose render, the observations' preview for
 * the dataset, no detections.
 *
 * The panel is a permanent tool surface: its primitives take the compact density, and each fold
 * keeps one row per setting, its explanations behind hints.
 */

import type { Playhead } from "@vitavision/workbench";
import { DensityProvider } from "@vitavision/ui";
import { type ReactNode, useState } from "react";

import { isTauri } from "../io/tauri";
import type { Baked } from "../kernel/etendue";
import type { Dataset } from "../kernel/native";
import { Fold } from "../panels/controls/Fold";
import { GlareStrip } from "./glare/GlareStrip";
import { useGlareState } from "./glare/store";
import { DatasetSummary } from "./panel/DatasetSummary";
import { type FoldId, useFold } from "./panel/folds";
import { useBlenderStatus } from "./panel/useBlenderStatus";
import { type ViewExtras, ViewControls } from "./panel/ViewControls";
import { useWallFacts } from "./wallStore";

/** Whose panel it is: the cell's image, or the evaluation of its dataset. */
export type PanelScope = "cell" | "evaluate";

/** The panel's width in the shell: room for the controls, the rest for the images. */
export const PANEL_SIZE = { defaultSize: 340, minSize: 300, maxSize: "40%" } as const;

function Section({
  id,
  title,
  fallback,
  summary,
  keepMounted = false,
  children,
}: {
  id: FoldId;
  title: string;
  /** Open unless the reader chose otherwise. */
  fallback: boolean;
  summary?: ReactNode;
  /** Keep the content mounted while folded (it holds state of its own). */
  keepMounted?: boolean;
  children: ReactNode;
}) {
  const [open, setOpen] = useFold(id, fallback);
  return (
    <Fold title={title} summary={summary} open={open} onOpenChange={setOpen} testId={`simulate-fold-${id}`}>
      {open || keepMounted ? <div className="min-w-0">{children}</div> : null}
    </Fold>
  );
}

export function SimulatePanel({
  scope,
  current,
  playhead,
  dataset,
  generating,
  view,
  pose,
  detector,
  blur,
  datasetSection,
  results,
  calibrate,
}: {
  scope: PanelScope;
  current: Baked;
  playhead: Playhead;
  dataset: Dataset | null;
  /** A dataset is being generated (or detected again). */
  generating: boolean;
  view: ViewExtras;
  /** "Render this pose" (the desktop app's), or null. */
  pose: ReactNode;
  /** The detector's settings (the desktop app's), or null. */
  detector: ReactNode;
  /** The blur's controls and preview (the kernel's: the browser has them too). */
  blur: ReactNode;
  /** The dataset's generation (desktop), or the observations' preview (browser). */
  datasetSection: ReactNode;
  /** The dataset's detections against the truth (desktop), or null. */
  results: ReactNode;
  /** The dataset's calibration, once there is a dataset, or null. */
  calibrate: ReactNode;
}) {
  const hasLasers = (current.loaded.scene.lasers ?? []).length > 0;
  const { glareLight, rendering } = useWallFacts();
  const reflections = useGlareState().on;
  // The dataset fold opens while there is none to show, and stays open once one is generated here.
  const [generated, setGenerated] = useState(false);
  if (generating && !generated) setGenerated(true);
  const native = isTauri();
  const blender = useBlenderStatus(current.loaded.origin, native);
  return (
    <DensityProvider value="compact">
      <div className="flex min-w-0 flex-col pb-3" data-testid="simulate-panel">
        <Section id="view" title="View" fallback summary={rendering ? "rendered" : "live"}>
          <ViewControls hasLasers={hasLasers} playhead={playhead} extras={view} />
        </Section>
        {scope === "cell" && (
          <>
            <Section id="pose" title="Render" fallback>
              {native ? (
                pose
              ) : (
                <p className="text-xs text-fg-muted" data-testid="render-pose-browser">
                  Rendering is the desktop app's: it runs Blender.
                </p>
              )}
            </Section>
            {detector !== null && (
              <Section id="detector" title="Detector" fallback>
                {detector}
              </Section>
            )}
            <Section id="blur" title="Blur" fallback={false}>
              {blur}
            </Section>
          </>
        )}
        {scope === "evaluate" && (
          <Section
            id="dataset"
            title="Dataset"
            fallback={dataset === null || generated}
            summary={<DatasetSummary blender={blender} native={native} captures={dataset?.gt.captures ?? null} />}
          >
            {datasetSection}
          </Section>
        )}
        {(results !== null || reflections) && (
          <Section id="results" title={scope === "cell" ? "Predicted" : "Results"} fallback>
            <div className="flex min-w-0 flex-col gap-3">
              {reflections && <GlareStrip playhead={playhead} light={glareLight} />}
              {results !== null && <div className="min-w-0 overflow-x-auto">{results}</div>}
            </div>
          </Section>
        )}
        {calibrate !== null && (
          <Section id="calibrate" title="Calibrate" fallback keepMounted>
            {calibrate}
          </Section>
        )}
      </div>
    </DensityProvider>
  );
}
