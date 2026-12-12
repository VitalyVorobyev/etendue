/**
 * The Real workspace's replays (desktop only, P24e): one at a time, owned here and not by a pane,
 * so a workspace switch loses neither its progress nor its Cancel. A replay renders every view of
 * the real run under the cell, detects and calibrates (minutes to tens of minutes); what is shown
 * is a replay's report and images, the one just run or one kept beside its run and read back.
 */

import { useSyncExternalStore } from "react";

import { parentDir } from "../io/tauri";
import { type Progress, type Stage, cancelRun } from "../kernel/native";
import {
  REPLAY_REPORT,
  type ReplayImage,
  type ReplayReport,
  type ReplayRequest,
  realReplay,
  realReplayImages,
} from "../kernel/replay";

/** Lines of the run's log kept. */
const LOG_LINES = 6;
/** How calibration-rs's stages arrive (`etendue_cli::real::control`). */
const STAGE_LINE = "calibration-rs: ";

/** The replay in flight. */
export interface ReplayRunning {
  id: string;
  name: string;
  /** The folder of the dataset it replays (`real/<dataset>`). */
  dataset: string;
  /** `Date.now()` when it started. */
  startedAt: number;
  /** The last step counted, and the calibration-rs stage running after it, if any. */
  progress: { stage: Stage; done: number; total: number } | null;
  calibrating: string | null;
  /** The last lines of its log. */
  log: string[];
}

/** A replay shown: its folder, report and images (loaded after the report). */
export interface ReplayShown {
  folder: string;
  name: string;
  /** The folder of the dataset it replays (`real/<dataset>`; the replay is in its `replays/`). */
  dataset: string;
  report: ReplayReport;
  images: ReplayImage[] | null;
  /** Why the images did not read. */
  imagesError: string | null;
}

/** A snapshot of the runner. Replaced, never mutated. */
export interface ReplayState {
  running: ReplayRunning | null;
  shown: ReplayShown | null;
  failure: string | null;
}

/** Reads a text file the studio may read (the datasets folder's). */
export type ReadText = (path: string) => Promise<string>;

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

const STAGE_LABEL: Record<Stage, string> = {
  ground_truth: "Ground truth",
  render: "Rendering",
  resample: "Resampling",
  detect: "Detecting",
  calibrate: "Calibrating",
};

/** What a replay is doing, in words: its stage, and the image it is on. */
export function replayLabel(r: ReplayRunning): string {
  if (r.calibrating !== null) return `Calibrating: ${r.calibrating}`;
  const p = r.progress;
  if (p === null) return "Building the cell and its ground truth…";
  const unit = p.stage === "calibrate" ? "" : "image ";
  return `${STAGE_LABEL[p.stage]}: ${unit}${p.done} of ${p.total}`;
}

/** The share of the current stage done. */
export function replayFraction(r: ReplayRunning): number {
  const p = r.progress;
  if (r.calibrating !== null) return 1;
  return p && p.total > 0 ? p.done / p.total : 0;
}

/** A duration in ms as `m:ss` (or `h:mm:ss`). */
export function clock(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  const two = (n: number) => String(n).padStart(2, "0");
  const [h, m] = [Math.floor(s / 3600), Math.floor((s % 3600) / 60)];
  return h > 0 ? `${h}:${two(m)}:${two(s % 60)}` : `${m}:${two(s % 60)}`;
}

export class ReplayRunner {
  #state: ReplayState = { running: null, shown: null, failure: null };
  readonly #listeners = new Set<() => void>();
  readonly #read: ReadText;
  /** Called after a replay ends: the kept replays are listed again. */
  readonly #onKept: () => Promise<void>;

  constructor(read: ReadText, onKept: () => Promise<void>) {
    this.#read = read;
    this.#onKept = onKept;
  }

  readonly get = (): ReplayState => this.#state;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #set(patch: Partial<ReplayState>): void {
    this.#state = { ...this.#state, ...patch };
    for (const l of this.#listeners) l();
  }

  #progress(id: string, p: Progress): void {
    const r = this.#state.running;
    if (r?.id !== id) return;
    if (p.kind === "step") {
      this.#set({ running: { ...r, progress: p, calibrating: null } });
      return;
    }
    const log = [...r.log, p.line].slice(-LOG_LINES);
    const calibrating = p.line.startsWith(STAGE_LINE) ? p.line.slice(STAGE_LINE.length) : r.calibrating;
    this.#set({ running: { ...r, log, calibrating } });
  }

  /** Replay `request`; ignored while one is in flight. Nothing starts it but this call. */
  readonly start = async (request: ReplayRequest): Promise<void> => {
    if (this.#state.running !== null) return;
    const id = `replay-${Date.now()}`;
    this.#set({
      running: {
        id,
        name: request.name,
        dataset: parentDir(request.run),
        startedAt: Date.now(),
        progress: null,
        calibrating: null,
        log: [],
      },
      failure: null,
    });
    let failure: string | null = null;
    try {
      const out = await realReplay(id, request, (p) => this.#progress(id, p));
      if (out.kind === "ok") {
        this.#set({ shown: shownOf(out.folder, out.report) });
      } else if (out.kind === "failed") failure = out.message;
    } catch (e) {
      failure = message(e);
    }
    this.#set({ running: null, failure });
    await this.#onKept();
    await this.#images();
  };

  /** Show the replay kept in `folder` (`name`): its report, then its images. */
  readonly show = async (folder: string, name: string): Promise<void> => {
    const dir = folder.replace(/[\\/]+$/, "");
    try {
      const report = JSON.parse(await this.#read(`${dir}/${REPLAY_REPORT}`)) as ReplayReport;
      this.#set({ shown: { ...shownOf(dir, report), name }, failure: null });
    } catch (e) {
      this.#set({ failure: message(e) });
      return;
    }
    await this.#images();
  };

  /**
   * Show nothing of a dataset but `dataset` (the one now shown): its replay shown and a failure
   * go; a replay in flight stays, and is shown again with its dataset.
   */
  readonly keepTo = (dataset: string | null): void => {
    const shown = this.#state.shown;
    if (shown !== null && shown.dataset !== dataset) this.#set({ shown: null, failure: null });
  };

  async #images(): Promise<void> {
    const shown = this.#state.shown;
    if (shown === null || shown.images !== null) return;
    let patch: Partial<ReplayShown>;
    try {
      patch = { images: await realReplayImages(shown.folder) };
    } catch (e) {
      patch = { images: [], imagesError: message(e) };
    }
    // Another replay may have been shown meanwhile.
    if (this.#state.shown?.folder === shown.folder) this.#set({ shown: { ...this.#state.shown, ...patch } });
  }

  readonly cancel = (): void => {
    const r = this.#state.running;
    if (r !== null) void cancelRun(r.id);
  };
}

/** A replay's folder (`<dataset>/replays/<name>`) shown with its report, its images to read. */
function shownOf(folder: string, report: ReplayReport): ReplayShown {
  const dir = folder.replace(/[\\/]+$/, "");
  return {
    folder: dir,
    name: dir.split(/[\\/]/).at(-1) ?? dir,
    dataset: parentDir(parentDir(dir)),
    report,
    images: null,
    imagesError: null,
  };
}

export function useReplayRun(runner: ReplayRunner): ReplayState {
  return useSyncExternalStore(runner.subscribe, runner.get, runner.get);
}
