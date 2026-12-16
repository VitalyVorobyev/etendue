/**
 * The studio's dataset run (Tauri shell only): at most one at a time, owned here and not by
 * the Dataset panel, so switching tabs neither loses its progress and its Cancel button nor
 * lets a second run start into the same folder. It is its own store, so a stream of Blender
 * log lines re-renders the panel only, and at most every `PUBLISH_MS`.
 */

import { toast } from "@vitavision/workbench";
import { useSyncExternalStore } from "react";

import {
  type CameraSummary,
  type Dataset,
  type DatasetRequest,
  type Progress,
  type Stage,
  cancelRun,
  detectDataset,
  generateDataset,
} from "../kernel/native";
import type { Studio } from "./studio";

/** A run in flight. */
export interface Run {
  id: string;
  step: { stage: Stage; done: number; total: number } | null;
  log: string[];
}

/** One detection of the dataset: the detector and what it found per camera. */
export interface Detection {
  detector: string;
  detection: CameraSummary[];
}

/** The dataset's last detection with each way of finding a ring grid's centres, to compare. */
export interface Detections {
  ellipse: Detection | null;
  photometric: Detection | null;
}

const NO_DETECTIONS: Detections = { ellipse: null, photometric: null };

/** A render of one pose ("Render this pose"): a scratch dataset of one capture, and the pose. */
export interface Preview {
  dataset: Dataset;
  /** The joint positions it was rendered at, per robot in the bake's order. */
  joints: number[][];
  /** The studio's generation it was rendered of: an edit or another scene makes it stale. */
  generation: number;
}

/** A snapshot of the runner. Replaced, never mutated. */
export interface RunnerState {
  run: Run | null;
  /** What the run in flight is. */
  purpose: "dataset" | "preview" | null;
  /** Why the last run failed. */
  failure: string | null;
  /** The detections of the dataset generated last. */
  detections: Detections;
  /** The last render of one pose, for the scene open now. */
  preview: Preview | null;
  /** Why the last render of one pose failed. */
  previewFailure: string | null;
}

/** Log lines kept per run. */
const LOG_KEEP = 200;
/** Progress reaches the UI at most this often (ms). */
const PUBLISH_MS = 100;

export class DatasetRunner {
  readonly #studio: Studio;
  #state: RunnerState = {
    run: null,
    purpose: null,
    failure: null,
    detections: NO_DETECTIONS,
    preview: null,
    previewFailure: null,
  };
  readonly #listeners = new Set<() => void>();
  /** The run as last reported, ahead of what is published. */
  #latest: Run | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;

  constructor(studio: Studio) {
    this.#studio = studio;
  }

  readonly get = (): RunnerState => this.#state;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #publish(patch: Partial<RunnerState>): void {
    if (this.#timer !== null) clearTimeout(this.#timer);
    this.#timer = null;
    this.#state = { ...this.#state, ...patch };
    for (const l of this.#listeners) l();
  }

  #progress(p: Progress): void {
    const r = this.#latest;
    if (r === null) return;
    this.#latest =
      p.kind === "step"
        ? { ...r, step: { stage: p.stage, done: p.done, total: p.total } }
        : { ...r, log: [...r.log, p.line].slice(-LOG_KEEP) };
    this.#timer ??= setTimeout(() => this.#publish({ run: this.#latest }), PUBLISH_MS);
  }

  /** Start a run of `request` for the scene and scenario loaded now; ignored while one runs. */
  readonly start = (request: DatasetRequest): void => {
    if (this.#latest !== null) return;
    const generation = this.#studio.generation();
    const id = `run-${Date.now()}`;
    this.#latest = { id, step: null, log: [] };
    this.#publish({ run: this.#latest, purpose: "dataset", failure: null, detections: NO_DETECTIONS });
    this.#studio.setDataset(null);
    let failure: string | null = null;
    let detections = NO_DETECTIONS;
    const centres = request.ringgridPhotometric ? "photometric" : "ellipse";
    void generateDataset(id, request, (p) => this.#progress(p))
      .then((outcome) => {
        if (outcome.kind === "ok") {
          const dataset: Dataset = {
            output: outcome.output,
            gt: outcome.gt,
            render: outcome.render,
            detector: outcome.detector ?? null,
            detection: outcome.detection,
            run: id,
          };
          if (outcome.detector) {
            detections = {
              ...NO_DETECTIONS,
              [centres]: { detector: outcome.detector, detection: outcome.detection },
            };
          }
          // A scene or scenario opened since the run started is not the one it rendered.
          if (this.#studio.setDatasetFor(generation, dataset)) {
            toast({ title: "Dataset generated", description: dataset.output, tone: "success", duration: 4000 });
          } else {
            toast({ title: "Dataset generated for a scene no longer open", description: dataset.output, tone: "info" });
          }
        } else if (outcome.kind === "cancelled") {
          toast({ title: "Dataset generation cancelled", tone: "info", duration: 2500 });
        } else {
          failure = outcome.message;
        }
      })
      .catch((e: unknown) => {
        failure = e instanceof Error ? e.message : String(e);
      })
      .finally(() => {
        this.#latest = null;
        this.#publish({ run: null, purpose: null, failure, detections });
      });
  };

  /**
   * Render one pose (`request` of one capture at `joints`, its output a scratch folder) and
   * detect in it; ignored while a run is going. The result is the preview, not the dataset.
   */
  readonly renderPose = (request: DatasetRequest, joints: number[][]): void => {
    if (this.#latest !== null) return;
    const generation = this.#studio.generation();
    const id = `pose-${Date.now()}`;
    this.#latest = { id, step: null, log: [] };
    this.#publish({ run: this.#latest, purpose: "preview", previewFailure: null });
    let failure: string | null = null;
    let preview = this.#state.preview;
    void generateDataset(id, request, (p) => this.#progress(p))
      .then((outcome) => {
        if (outcome.kind === "ok") {
          // A scene opened or edited since is not the one it rendered.
          if (this.#studio.generation() === generation) {
            preview = {
              dataset: {
                output: outcome.output,
                gt: outcome.gt,
                render: outcome.render,
                detector: outcome.detector ?? null,
                detection: outcome.detection,
                run: id,
              },
              joints,
              generation,
            };
          }
        } else if (outcome.kind === "cancelled") {
          toast({ title: "Render cancelled", tone: "info", duration: 2500 });
        } else {
          failure = outcome.message;
        }
      })
      .catch((e: unknown) => {
        failure = e instanceof Error ? e.message : String(e);
      })
      .finally(() => {
        this.#latest = null;
        this.#publish({ run: null, purpose: null, previewFailure: failure, preview });
      });
  };

  /** Drop the preview (the scene it was rendered of is gone). */
  readonly clearPreview = (): void => {
    if (this.#state.preview !== null) this.#publish({ preview: null });
  };

  /** Detect again in the rendered `dataset`, without rendering; ignored while a run is going. */
  readonly detect = (dataset: Dataset, ringgridPhotometric: boolean): void => {
    if (this.#latest !== null) return;
    const generation = this.#studio.generation();
    const id = `detect-${Date.now()}`;
    this.#latest = { id, step: null, log: [] };
    this.#publish({ run: this.#latest, purpose: "dataset", failure: null });
    let failure: string | null = null;
    let { detections } = this.#state;
    void detectDataset(id, { output: dataset.output, ringgridPhotometric }, (p) => this.#progress(p))
      .then((outcome) => {
        if (outcome.kind === "ok") {
          const found = { detector: outcome.detector, detection: outcome.detection };
          // The images are the same: the dataset keeps its run, and so its images' URLs.
          if (this.#studio.setDatasetFor(generation, { ...dataset, ...found })) {
            detections = { ...detections, [ringgridPhotometric ? "photometric" : "ellipse"]: found };
            toast({ title: "Detected", description: outcome.detector, tone: "success", duration: 3000 });
          }
        } else if (outcome.kind === "cancelled") {
          toast({ title: "Detection cancelled", tone: "info", duration: 2500 });
        } else {
          failure = outcome.message;
        }
      })
      .catch((e: unknown) => {
        failure = e instanceof Error ? e.message : String(e);
      })
      .finally(() => {
        this.#latest = null;
        this.#publish({ run: null, purpose: null, failure, detections });
      });
  };

  /** Ask the run in flight to stop. */
  readonly cancel = (): void => {
    if (this.#latest !== null) void cancelRun(this.#latest.id);
  };
}

/** The runner's current state, re-rendering on change. */
export function useDatasetRun(runner: DatasetRunner): RunnerState {
  return useSyncExternalStore(runner.subscribe, runner.get, runner.get);
}
