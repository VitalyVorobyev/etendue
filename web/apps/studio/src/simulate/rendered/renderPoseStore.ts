/**
 * What "Render this pose" was set to for the open cell: the photometric document chosen, the
 * overrides, the quality. Held outside the controls so that folding them away loses nothing; a
 * cell opened anew starts from the document's values again. Not remembered across reloads.
 */

import { createStore, useStore } from "../../state/externalStore";
import { NO_OVERRIDES, type Overrides, type Quality } from "./preview";

export interface PoseSettings {
  /** The document chosen by name, or null for the cell's own, else the project's for its cameras. */
  chosen: string | null;
  overrides: Overrides;
  quality: Quality;
  /** The camera to render, `ALL_CAMERAS`, or null for the one the wall shows alone, else the first. */
  camera: string | null;
}

/** Every camera, in {@link PoseSettings.camera}: no id is empty. */
export const ALL_CAMERAS = "";

const FRESH: PoseSettings = { chosen: null, overrides: NO_OVERRIDES, quality: "quick", camera: null };

const store = createStore<{ cell: string | null; settings: PoseSettings }>({ cell: null, settings: FRESH });

/** `cell`'s settings and a setter that patches them (a function of the latest, like `setState`). */
export function usePoseSettings(
  cell: string,
): [PoseSettings, (patch: Partial<PoseSettings> | ((s: PoseSettings) => Partial<PoseSettings>)) => void] {
  const s = useStore(store);
  const settings = s.cell === cell ? s.settings : FRESH;
  const set = (patch: Partial<PoseSettings> | ((s: PoseSettings) => Partial<PoseSettings>)) => {
    const now = store.get();
    const base = now.cell === cell ? now.settings : FRESH;
    store.set({ cell, settings: { ...base, ...(typeof patch === "function" ? patch(base) : patch) } });
  };
  return [settings, set];
}
