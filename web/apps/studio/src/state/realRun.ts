/**
 * The Real workspace's runs (desktop only, P20e): one at a time, owned here and not by a pane, so
 * switching workspaces loses neither its progress nor its Cancel button. A run calibrates the
 * dataset (or reads calibration-rs's export of it), then twins it; the planner's split-half check
 * runs on the kept real run. What it shows is a kept dataset's last twin report and check, read
 * back from the datasets folder.
 */

import { useSyncExternalStore } from "react";

import { type Progress, type Stage, cancelRun } from "../kernel/native";
import {
  type KeptReal,
  type RealCalibrated,
  type SplitHalfView,
  TWIN_REPORT,
  type TwinReport,
  realCalibrate,
  realKept,
  realKeptSplitHalf,
  realSplitHalf,
  realTwin,
} from "../kernel/real";

/** What a run is doing. */
export type RealStep = "calibrate" | "twin" | "split_half";

/** The run in flight. */
export interface RealRunning {
  id: string;
  step: RealStep;
  progress: { stage: Stage; done: number; total: number } | null;
}

/** What a run is asked: the dataset (an id or a folder), calibration-rs's export of it or none, the twin's trials. */
export interface RealRequest {
  dataset: string;
  exportPath: string | null;
  trials: number;
  seed: number;
}

/** A snapshot of the runner. Replaced, never mutated. */
export interface RealState {
  running: RealRunning | null;
  /** The real run shown, its twin report and split-half check, if any. */
  calibrated: RealCalibrated | null;
  report: TwinReport | null;
  splitHalf: SplitHalfView | null;
  /** The kept datasets, and the one shown. */
  kept: KeptReal[];
  shown: string | null;
  failure: string | null;
}

/** Reads a text file the studio may read (the datasets folder's). */
export type ReadText = (path: string) => Promise<string>;

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export class RealRunner {
  #state: RealState = {
    running: null,
    calibrated: null,
    report: null,
    splitHalf: null,
    kept: [],
    shown: null,
    failure: null,
  };
  readonly #listeners = new Set<() => void>();
  readonly #read: ReadText;

  constructor(read: ReadText) {
    this.#read = read;
  }

  readonly get = (): RealState => this.#state;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #set(patch: Partial<RealState>): void {
    this.#state = { ...this.#state, ...patch };
    for (const l of this.#listeners) l();
  }

  #begin(step: RealStep): string {
    const id = `real-${step}-${Date.now()}`;
    this.#set({ running: { id, step, progress: null }, failure: null });
    return id;
  }

  #progress(id: string, p: Progress): void {
    const r = this.#state.running;
    if (p.kind === "step" && r?.id === id) this.#set({ running: { ...r, progress: p } });
  }

  /** The kept datasets, listed again. */
  readonly refresh = async (): Promise<void> => {
    try {
      this.#set({ kept: await realKept() });
    } catch (e) {
      this.#set({ failure: message(e) });
    }
  };

  /** Calibrate (or import) the dataset, then twin it; ignored while a run is in flight. */
  readonly start = async (request: RealRequest): Promise<void> => {
    if (this.#state.running !== null) return;
    let id = this.#begin("calibrate");
    try {
      const calibrated = await realCalibrate(id, request.dataset, request.exportPath, (p) => this.#progress(id, p));
      if (calibrated.kind !== "ok") {
        this.#end(calibrated.kind === "failed" ? calibrated.message : null);
        return;
      }
      const { kind: _, ...real } = calibrated;
      this.#set({ calibrated: real, report: null, splitHalf: null, shown: folderName(real.run) });
      id = this.#begin("twin");
      const twin = await realTwin(id, real.run, request.trials, request.seed, (p) => this.#progress(id, p));
      if (twin.kind === "ok") {
        const { kind: __, ...report } = twin;
        this.#set({ report });
      }
      this.#end(twin.kind === "failed" ? twin.message : null);
    } catch (e) {
      this.#end(message(e));
    }
    await this.refresh();
  };

  /** The planner's split-half check of the real run shown. */
  readonly checkPlanner = async (random: number, seed: number): Promise<void> => {
    const run = this.#state.calibrated?.run;
    if (this.#state.running !== null || !run) return;
    const id = this.#begin("split_half");
    try {
      const out = await realSplitHalf(id, run, random, seed, (p) => this.#progress(id, p));
      if (out.kind === "ok") {
        const { kind: _, ...view } = out;
        this.#set({ splitHalf: view });
      }
      this.#end(out.kind === "failed" ? out.message : null);
    } catch (e) {
      this.#end(message(e));
    }
    await this.refresh();
  };

  #end(failure: string | null): void {
    this.#set({ running: null, failure });
  }

  /**
   * Show a kept dataset: its real run (for a replay), its last twin report and split-half check.
   * Without a twin, the real run's summary is read from its own report.
   */
  readonly show = async (kept: KeptReal): Promise<void> => {
    if (this.#state.running !== null) return;
    const folder = kept.folder.replace(/[\\/]+$/, "");
    try {
      const report = kept.twin ? (JSON.parse(await this.#read(`${folder}/twin/${TWIN_REPORT}`)) as TwinReport) : null;
      const splitHalf = kept.split_half ? await realKeptSplitHalf(kept.folder) : null;
      const config = JSON.parse(await this.#read(`${folder}/real/config.json`)) as { export?: string | null };
      const summary = report ?? (await this.#realSummary(folder, kept.name));
      this.#set({
        shown: kept.name,
        calibrated: summary
          ? {
              run: `${folder}/real`,
              dataset: summary.dataset,
              topology: summary.topology,
              usable_views: summary.usable_views,
              total_views: summary.total_views,
              imported: config.export != null,
            }
          : null,
        report,
        splitHalf,
        failure: null,
      });
    } catch (e) {
      this.#set({ failure: message(e) });
    }
  };

  /** The summary of the real run kept in `folder` (its `real/report.json`), named `name`. */
  async #realSummary(
    folder: string,
    name: string,
  ): Promise<{ dataset: string; topology: string; usable_views: number; total_views: number } | null> {
    const run = JSON.parse(await this.#read(`${folder}/real/report.json`)) as {
      reports?: { real?: { topology: string; usable_views: number; total_views: number } | null }[];
    };
    const real = run.reports?.[0]?.real;
    return real ? { dataset: name, ...real } : null;
  }

  readonly cancel = (): void => {
    const r = this.#state.running;
    if (r !== null) void cancelRun(r.id);
  };
}

function folderName(run: string): string {
  const parts = run.replace(/[\\/]+$/, "").split(/[\\/]/);
  return parts.at(-2) ?? run;
}

export function useRealRun(runner: RealRunner): RealState {
  return useSyncExternalStore(runner.subscribe, runner.get, runner.get);
}
