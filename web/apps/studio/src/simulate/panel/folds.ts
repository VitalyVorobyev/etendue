/**
 * Which folds of the camera wall's controls panel are open: the reader's choices, remembered across
 * reloads. A fold nobody opened or closed takes its default.
 */

import { createStore, stored, useStore } from "../../state/externalStore";

export type FoldId = "view" | "pose" | "detector" | "blur" | "dataset" | "results" | "calibrate";

export const FOLD_IDS: readonly FoldId[] = ["view", "pose", "detector", "blur", "dataset", "results", "calibrate"];

export type FoldChoices = Partial<Record<FoldId, boolean>>;

const KEY = "etendue-studio:simulate-folds";

/** The choices `raw` (stored JSON) holds; anything else is no choice. */
export function parseFolds(raw: unknown): FoldChoices {
  if (typeof raw !== "object" || raw === null) return {};
  const v = raw as Record<string, unknown>;
  const out: FoldChoices = {};
  for (const id of FOLD_IDS) {
    const open = v[id];
    if (typeof open === "boolean") out[id] = open;
  }
  return out;
}

export const foldStore = createStore<FoldChoices>(parseFolds(stored(KEY)), (s) =>
  localStorage.setItem(KEY, JSON.stringify(s)),
);

/** Fold `id`'s open state (the reader's choice, else `fallback`) and its setter. */
export function useFold(id: FoldId, fallback: boolean): [boolean, (open: boolean) => void] {
  const choices = useStore(foldStore);
  return [choices[id] ?? fallback, (open) => foldStore.set({ [id]: open })];
}
