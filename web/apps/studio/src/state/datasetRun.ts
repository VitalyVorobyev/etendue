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
  type DetectorSection,
  type Outcome,
  type Progress,
  type Stage,
  cancelRun,
  detectDataset,
  generateDataset,
} from "../kernel/native";
import { PREVIEW_CAPTURE } from "../simulate/rendered/preview";
import { RenderedSource } from "../simulate/rendered/source";
import { type Attempt, foundIn, nextNumber, withAttempt } from "./attempts";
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

/** What a render of one pose is asked and recorded with. */
export interface PoseRender {
  cell: string;
  request: DatasetRequest;
  joints: number[][];
  slot: number;
  light: string;
  settings: Record<string, string>;
}

/** A snapshot of the runner. Replaced, never mutated. */
export interface RunnerState {
  run: Run | null;
  /** What the run in flight is. */
  purpose: "dataset" | "preview" | "instant" | null;
  /** Why the last run failed. */
  failure: string | null;
  /** The detections of the dataset generated last. */
  detections: Detections;
  /** The attempts at the open cell's image, oldest first (`./attempts`). */
  attempts: readonly Attempt[];
  /** The attempt the cameras show, and the one beside it, by number. */
  shown: number | null;
  compared: number | null;
  /** Why the last attempt failed. */
  attemptFailure: string | null;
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
    attempts: [],
    shown: null,
    compared: null,
    attemptFailure: null,
  };
  readonly #listeners = new Set<() => void>();
  /** The run as last reported, ahead of what is published. */
  #latest: Run | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  /** The last detection asked for while a run was going. */
  #queued: (() => void) | null = null;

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
        } else if (outcome.kind === "failed") {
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
   * Render one pose (one capture, its output a scratch folder) and detect in it, as a new attempt;
   * ignored while a run is going. Asked to use kept renders only, it may make none.
   */
  readonly renderPose = ({ cell, request, joints, slot, light, settings }: PoseRender): void => {
    const generation = this.#studio.generation();
    this.#attempt(
      async (id) => {
        const outcome = await generateDataset(id, request, (p) => this.#progress(p));
        if (outcome.kind !== "ok") return outcome;
        const { output, gt, render, detector = null, detection } = outcome;
        const dataset = { output, gt, render, detector, detection, run: id };
        const { cameras, detector: asked = null } = request;
        return { cell, dataset, slot, light, joints, generation, cameras, settings, detector: asked };
      },
      request.reuse?.only ? "instant" : "preview",
    );
  };

  /**
   * Detect again in the image the cameras show, as a new attempt: `detector`'s settings, described
   * by `text`. Asked while a run is going, it follows it, on the attempt shown then.
   */
  readonly redetect = (detector: DetectorSection, text: string): void => {
    if (this.#latest !== null) {
      this.#queued = this.#state.purpose !== "dataset" ? () => this.redetect(detector, text) : null;
      return;
    }
    const from = attemptOf(this.#state, this.#state.shown);
    if (from === null) return;
    this.#attempt(async (id) => {
      const outcome = await detectDataset(id, { output: from.dataset.output, detector }, (p) => this.#progress(p));
      if (outcome.kind !== "ok") return outcome;
      // The images are the same: the attempt keeps their run, and so their URLs.
      const dataset = { ...from.dataset, detector: outcome.detector, detection: outcome.detection };
      return { ...from, dataset, settings: { ...from.settings, detector: text }, detector };
    });
  };

  /** Run `make` and keep what it made as an attempt, unless another cell was opened since. */
  #attempt(
    make: (id: string) => Promise<Made | Exclude<Outcome, { kind: "ok" }>>,
    purpose: "preview" | "instant" = "preview",
  ): void {
    if (this.#latest !== null) return;
    const id = `pose-${Date.now()}`;
    this.#latest = { id, step: null, log: [] };
    this.#publish({ run: this.#latest, purpose, attemptFailure: null });
    let failure: string | null = null;
    let made: Partial<RunnerState> = {};
    void make(id)
      .then(async (m) => {
        if ("kind" in m) {
          if (m.kind === "failed") failure = m.message;
          else if (m.kind === "cancelled") toast({ title: "Cancelled", tone: "info", duration: 2500 });
          return;
        }
        // Its marks are read now: a later detection rewrites the folder's.
        const source = new RenderedSource(m.dataset.output, m.dataset.run);
        await source.read(PREVIEW_CAPTURE);
        if (this.#studio.openCell() !== m.cell) return;
        const n = nextNumber(this.#state.attempts, m.cell);
        const attempts = withAttempt(this.#state.attempts, {
          ...m,
          n,
          source,
          found: foundIn(source.peek(PREVIEW_CAPTURE), m.cameras),
        });
        const kept = attempts.some((a) => a.n === this.#state.compared);
        made = { attempts, shown: n, ...(!kept && { compared: null }) };
      })
      .catch((e: unknown) => {
        failure = e instanceof Error ? e.message : String(e);
      })
      .finally(() => {
        this.#latest = null;
        this.#publish({ run: null, purpose: null, attemptFailure: failure, ...made });
        const next = this.#queued;
        this.#queued = null;
        next?.();
      });
  }

  /** Show attempt `n` on the cameras. */
  readonly show = (n: number): void => {
    const compared = this.#state.compared === n ? null : this.#state.compared;
    this.#publish({ shown: n, compared });
  };

  /** Show attempt `n` beside the one shown, or none. */
  readonly compare = (n: number | null): void => {
    this.#publish({ compared: n === this.#state.shown ? null : n });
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

/** What an attempt is made of, before it is numbered and its marks are read. */
type Made = Omit<Attempt, "n" | "source" | "found">;

/** Attempt `n` of `state`, if it is kept. */
export function attemptOf(state: Pick<RunnerState, "attempts">, n: number | null): Attempt | null {
  return state.attempts.find((a) => a.n === n) ?? null;
}

/** The runner's current state, re-rendering on change. */
export function useDatasetRun(runner: DatasetRunner): RunnerState {
  return useSyncExternalStore(runner.subscribe, runner.get, runner.get);
}
