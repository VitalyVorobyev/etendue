/**
 * The open cell's predicted score and the search for a better light: asked of the shell, kept here
 * so that switching workspaces loses neither. A score is asked again as the cell changes; an answer
 * to an earlier question is dropped.
 */

import { cancelRun } from "../kernel/native";
import { createStore, useStore } from "../state/externalStore";
import {
  type CellRequest,
  type Score,
  type SearchOptions,
  type SearchProgress,
  type Suggestions,
  sameRequest,
  scoreLight,
  suggestLight,
} from "./predict";

interface PredictState {
  /** What the last score was asked for. */
  asked: CellRequest | null;
  score: Score | null;
  /** Why there is no score of what was asked. */
  why: string | null;
  scoring: boolean;
  options: SearchOptions;
  search: { runId: string; progress: SearchProgress | null } | null;
  /** What the last search found, and for which cell. */
  found: { request: CellRequest; result: Suggestions } | null;
  searchError: string | null;
}

export const predictStore = createStore<PredictState>({
  asked: null,
  score: null,
  why: null,
  scoring: false,
  options: { max_lights: 4, max_power_w: null, clear_radius_m: 0.15 },
  search: null,
  found: null,
  searchError: null,
});

export const usePredict = (): PredictState => useStore(predictStore);

/** Ask for `request`'s score, unless it is the one asked last. One at a time: the latest is next. */
export async function askScore(request: CellRequest): Promise<void> {
  if (sameRequest(predictStore.get().asked, request)) return;
  const busy = predictStore.get().scoring;
  predictStore.set({ asked: request, scoring: true });
  if (busy) return;
  for (;;) {
    const now = predictStore.get().asked!;
    let answer: { score: Score | null; why: string | null };
    try {
      answer = { score: await scoreLight(now), why: null };
    } catch (e) {
      answer = { score: null, why: String(e) };
    }
    const latest = predictStore.get().asked === now;
    if (latest) {
      predictStore.set({ ...answer, scoring: false });
      return;
    }
  }
}

let runs = 0;

export async function startSearch(request: CellRequest): Promise<void> {
  if (predictStore.get().search) return;
  const runId = `light-${++runs}`;
  predictStore.set({ search: { runId, progress: null }, found: null, searchError: null });
  try {
    const result = await suggestLight(runId, request, predictStore.get().options, (progress) => {
      if (predictStore.get().search?.runId === runId) predictStore.set({ search: { runId, progress } });
    });
    predictStore.set({ search: null, found: { request, result } });
  } catch (e) {
    predictStore.set({ search: null, searchError: String(e) });
  }
}

/** Stop the search: it answers with the best it has. */
export function stopSearch(): void {
  const { search } = predictStore.get();
  if (search) void cancelRun(search.runId);
}
