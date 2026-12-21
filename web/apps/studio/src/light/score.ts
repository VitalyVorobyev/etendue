/**
 * *Score this cell* (ADR 0014): the open cell's scene, scenario and photometric document sent to
 * calib-light through the shell (`calib_light_score`, which writes them as the station files the
 * server reads and posts them), and the prediction kept for the cell it is of. Scored on demand:
 * an edit marks the prediction stale rather than asking again, so typing never calls the server.
 */

import type { ScenarioSpec, SceneSpec } from "@etendue/wasm";
import { invoke } from "@tauri-apps/api/core";

import type { PhotometricRequest } from "../kernel/native";
import { createStore, useStore } from "../state/externalStore";
import { type Predicted, mapScore } from "./calibLight";

/** What is scored: the cell as edited and the document with the studio's overrides. */
export interface ScoreInputs {
  scene: SceneSpec;
  origin: string | null;
  scenario: ScenarioSpec;
  photometric: PhotometricRequest;
}

interface ScoreState {
  /** The cell the last request was of (its file, else its label). */
  cell: string | null;
  /** The inputs of the last request, scored or not. */
  inputs: ScoreInputs | null;
  running: boolean;
  result: Predicted | null;
  error: string | null;
}

const store = createStore<ScoreState>({ cell: null, inputs: null, running: false, result: null, error: null });

export const useScore = (): ScoreState => useStore(store);

/** Whether `a` and `b` are the same cell, as edited, with the same document and overrides. */
export function sameInputs(a: ScoreInputs | null, b: ScoreInputs | null): boolean {
  if (a === null || b === null) return a === b;
  return (
    a.scene === b.scene &&
    a.scenario === b.scenario &&
    a.origin === b.origin &&
    JSON.stringify(a.photometric) === JSON.stringify(b.photometric)
  );
}

/** Score `inputs` of `cell` with the running server; the answer, or why not, lands in the store. */
export async function scoreCell(cell: string, inputs: ScoreInputs): Promise<void> {
  if (store.get().running) return;
  store.set({ cell, inputs, running: true, error: null, result: null });
  try {
    const answer = await invoke<unknown>("calib_light_score", { request: inputs });
    if (sameInputs(store.get().inputs, inputs)) store.set({ running: false, result: mapScore(answer) });
  } catch (e) {
    if (sameInputs(store.get().inputs, inputs)) store.set({ running: false, error: String(e) });
  }
}
