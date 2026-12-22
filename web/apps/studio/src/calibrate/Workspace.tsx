/**
 * What Cell and Evaluate compute of the open cell's images: the dataset (generated in the desktop app, previewed in a browser), its
 * calibration against the truth, and what a calibration observes in each camera, or the residuals
 * of the last one: the camera wall beside the studio's 3-D view (this draws the estimate in it),
 * and the one controls panel (`SimulatePanel`) that sets them.
 */

import type { FrameTreeRuntime } from "@vitavision/three";
import { SegmentedControl } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { type ReactNode, useCallback, useMemo, useState } from "react";

import { BlurFold } from "../simulate/blur/BlurFold";
import { CameraWall } from "../simulate/CameraWall";
import { PREVIEW_FOLDER } from "../simulate/rendered/preview";
import { DetectorPanel } from "../simulate/rendered/DetectorPanel";
import { useScratchFolder } from "../simulate/rendered/useScratchFolder";
import { InstantLight } from "../simulate/rendered/InstantLight";
import { RenderPose } from "../simulate/rendered/RenderPose";
import { useDiskDataset } from "../simulate/rendered/useDiskDataset";
import { type PanelScope, SimulatePanel } from "../simulate/SimulatePanel";

import { type Bank, type Project, itemsOf } from "../io/project";
import { isTauri } from "../io/tauri";
import type { Baked } from "../kernel/etendue";
import type { Dataset } from "../kernel/native";
import type { PoseSource } from "../kernel/posed";
import { CalibratePanel } from "../panels/CalibratePanel";
import { DatasetPanel, hasRinggrid } from "../panels/DatasetPanel";
import { DetectionPanel } from "../panels/DetectionPanel";
import type { CalibrationRunner } from "../state/calibrationRun";
import { useCalibrationRun } from "../state/calibrationRun";
import { type DatasetRunner, useDatasetRun } from "../state/datasetRun";
import type { Studio } from "../state/studio";
import { estimateDrawing, observedAt as observedIn } from "./compare";
import { CALIBRATE_FORM, type CalibrateForm, noiseOf } from "./observationForm";
import { ObservationPreview } from "./ObservationPreview";
import { useObservations } from "./observations";
import type { ViewChoice } from "./ResidualViews";
import { useResiduals } from "./useResiduals";
import { KernelError } from "../panels/KernelError";
import { Predicted } from "../light/Predicted";

export interface CalibrateWorkspace {
  /** The controls panel: the view, the pose render, the dataset, its detections, the calibration. */
  panel: ReactNode;
  /** Every camera's image with its observations or residuals, beside the 3-D view. */
  observations: ReactNode;
  /** The last calibration's estimate, to draw in the 3-D view. */
  estimate: ReturnType<typeof estimateDrawing> | null;
}

export function useCalibrateWorkspace({
  active,
  scope,
  studio,
  current,
  dataset,
  project,
  bank,
  example,
  runner,
  calibration,
  runtime,
  poses,
  playhead,
}: {
  /** Whether the workspace shows: what it computes is computed only then. */
  active: boolean;
  /** Whose panel: Cell's (the image) or Evaluate's (the dataset and its calibration). */
  scope: PanelScope;
  studio: Studio;
  current: Baked | null;
  dataset: Dataset | null;
  project: Project | null;
  bank: Bank | null;
  /** The open cell's id. */
  example: string;
  runner: DatasetRunner;
  calibration: CalibrationRunner;
  runtime: FrameTreeRuntime | null;
  poses: PoseSource | null;
  playhead: Playhead;
}): CalibrateWorkspace {
  // What it calibrates from, how much the 3-D view exaggerates the estimate, and the camera whose
  // observations it shows.
  const [form, setForm] = useState<CalibrateForm>(CALIBRATE_FORM);
  const [estimateScale, setEstimateScale] = useState(100);
  const calibrationRun = useCalibrationRun(calibration);
  const datasetRun = useDatasetRun(runner);
  // A calibration's residuals in the camera view: which view was chosen, their magnification,
  // and whether the view shows them or the observations of the form.
  const [residualView, setResidualView] = useState<ViewChoice | null>(null);
  const [residualScale, setResidualScale] = useState(10);
  const [layer, setLayer] = useState<"observations" | "residuals">("residuals");

  const native = isTauri();
  const scene = current?.loaded.scene;
  const cameras = scene?.cameras ?? [];
  // What a calibration of the open scene observes: exact, or with the form's noise; a detector's
  // observations are not previewed.
  const observeNoise = useMemo(
    () => (!active ? null : form.source === "noisy" ? noiseOf(form.noise) : form.source === "exact" ? {} : null),
    [active, form],
  );
  const { observations, error: observeError } = useObservations(current, observeNoise);
  const observedAt = useCallback(
    (camera: string, k: number) => (current ? observedIn(observations, current.baked, camera, k) : null),
    [current, observations],
  );
  // A project opened for writing keeps its datasets and calibration runs (ADR 0009); otherwise a
  // dataset keeps its own runs.
  const projectFolder =
    project?.write && project.source.absolute ? project.source.absolute(project.root).replace(/[\\/]+$/, "") : null;
  const isCell = project?.cells.some((c) => c.id === example) ?? false;
  const cellName = isCell ? example.split("/").at(-1) : undefined;
  const projectDatasets = projectFolder && cellName ? `${projectFolder}/datasets/${cellName}` : null;
  // "Render this pose" writes apart from the designed datasets.
  // A cell of no such project renders into the studio's own datasets folder.
  const scratch = useScratchFolder(native && active);
  const previewOutput =
    projectFolder && cellName
      ? `${projectFolder}/datasets/${PREVIEW_FOLDER}/${cellName}`
      : scratch && current
        ? `${scratch}/${PREVIEW_FOLDER}/${current.loaded.label.replaceAll(/[^\w-]+/g, "_")}`
        : null;
  // The cell's photometric documents: its own (in its folder), and the project's.
  const documents = useMemo(
    () => (project ? { source: project.source, root: project.root, cell: isCell ? example : null } : null),
    [project, isCell, example],
  );
  // The calibration procedures the project sees (its own, the bank's, the built-ins), and where an
  // edited one can be kept.
  const procedures = useMemo(() => new Map(project ? itemsOf(project, "procedure") : []), [project]);
  const saveProcedure = useMemo(
    () =>
      project?.write
        ? { where: "project", put: studio.saveLibraryItem }
        : bank?.write
          ? { where: "bank", put: studio.saveToBank }
          : null,
    [project, bank, studio],
  );
  // The last calibration of this dataset (its first trial), drawn over the truth in 3-D.
  const calibrated =
    dataset && calibrationRun.result?.dir === dataset.output ? (calibrationRun.result.run.reports[0] ?? null) : null;
  const estimate = useMemo(() => {
    if (!active || !calibrated || !current) return null;
    const extent = (id: string) => {
      try {
        return current.session.targetExtent(id) ?? null;
      } catch {
        return null;
      }
    };
    return estimateDrawing(calibrated, estimateScale, current.loaded.scene, current.baked, extent);
  }, [active, calibrated, current, estimateScale]);
  const residualsAt = useResiduals(calibrated, current?.baked ?? null, residualScale);
  // The cell's dataset on disk, when it has one and none was generated in this session.
  const disk = useDiskDataset({
    active,
    studio,
    cell: example,
    folder: projectDatasets,
    dataset,
    running: datasetRun.run !== null,
  });
  const showResiduals = residualsAt !== undefined && layer === "residuals";
  // A view chosen in the residual table: its camera in the camera view, the playhead at its capture.
  const chooseView = (v: ViewChoice) => {
    const k = current?.baked.samples.findIndex((s) => s.capture?.id === v.capture) ?? -1;
    if (k >= 0) playhead.set(k);
    setResidualView(v);
    setLayer("residuals");
  };

  const cellKey = current ? (current.loaded.origin ?? `label:${current.loaded.label}`) : "";
  if (!current) return { panel: null, observations: null, estimate: null };
  const lasers = (scene?.lasers ?? []).length > 0;
  const calibratePanel = dataset && (
    <section aria-label="Calibrate">
      <CalibratePanel
        dataset={dataset}
        cameras={cameras.map((c) => c.id)}
        lasers={lasers}
        runner={calibration}
        form={form}
        onForm={setForm}
        scale={estimateScale}
        onScale={setEstimateScale}
        runsFolder={projectFolder ? `${projectFolder}/runs` : `${dataset.output}/runs`}
        view={residualView}
        onView={chooseView}
        residualScale={residualScale}
        onResidualScale={setResidualScale}
        procedures={procedures}
        tilted={cameras.some((c) => c.params.sensor.type === "scheimpflug")}
        saveProcedure={saveProcedure}
      />
    </section>
  );
  const trials = calibrationRun.result?.run.reports.length ?? 1;
  const hint = showResiduals
    ? `The calibration's residuals${trials > 1 ? " (first trial)" : ""} at each capture: a dot is an observed point (green within the RMS, amber up to twice it, red beyond), a cross its reprojection, the line the residual ×${residualScale}.`
    : form.source === "detected"
      ? "The detector's observations are in the dataset's images."
      : observeError === null
        ? "At a capture, a dot is what the calibration observes (an outlier larger, in red) and a cross the truth; a cross without a dot was dropped."
        : null;
  const pose = {
    current,
    playhead,
    runner,
    project: documents,
    output: previewOutput,
    lastEdit: studio.get().undo.at(-1) ?? null,
  };
  const observationsPane = (
    <>
      {native && scope === "cell" && <InstantLight {...pose} />}
      <CameraWall
        current={current}
        runtime={runtime}
        poses={poses}
        playhead={playhead}
        dataset={dataset}
        datasetFailure={disk.failure}
        runner={scope === "cell" ? runner : null}
        generation={studio.generation()}
        observedAt={showResiduals ? undefined : observedAt}
        residualsAt={showResiduals ? residualsAt : undefined}
      />
    </>
  );
  const panel = (
    <SimulatePanel
      scope={scope}
      current={current}
      playhead={playhead}
      dataset={dataset}
      generating={datasetRun.run !== null && datasetRun.purpose === "dataset"}
      view={{
        onOpenDataset: disk.open,
        hint,
        residuals: showResiduals,
        error: observeError !== null && !showResiduals && form.source !== "detected" && (
          <KernelError title="The kernel could not observe the captures" failure={observeError} />
        ),
        controls: residualsAt && (
          <SegmentedControl
            aria-label="Camera view shows"
            value={layer}
            options={[
              { value: "residuals", label: "Residuals" },
              { value: "observations", label: "Observations" },
            ]}
            onValueChange={(v) => (v === "residuals" || v === "observations") && setLayer(v)}
          />
        ),
      }}
      pose={native && <RenderPose {...pose} />}
      detector={native ? <DetectorPanel scene={current.loaded.scene} cell={cellKey} runner={runner} /> : null}
      blur={<BlurFold current={current} playhead={playhead} poses={poses} project={documents} />}
      datasetSection={
        native ? (
          <DatasetPanel
            current={current}
            dataset={dataset}
            runner={runner}
            projectFolder={projectDatasets}
            documents={documents}
          />
        ) : (
          <ObservationPreview form={form} onForm={setForm} lasers={lasers} observations={observations} />
        )
      }
      // A ring grid's centres can be found two ways: the rendered dataset is detected again with either.
      results={
        !native ? null : scope === "cell" ? (
          <Predicted current={current} documents={documents} />
        ) : (
          <DetectionPanel
            dataset={dataset}
            detections={datasetRun.detections}
            running={datasetRun.run !== null}
            onDetect={
              dataset?.render && scene && hasRinggrid(scene)
                ? (photometric) => runner.detect(dataset, photometric)
                : null
            }
          />
        )
      }
      calibrate={scope === "evaluate" ? calibratePanel : null}
    />
  );
  return { panel, observations: observationsPane, estimate };
}
