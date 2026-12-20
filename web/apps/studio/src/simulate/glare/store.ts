/**
 * The Reflections overlay's state, shared by the camera wall (which computes it), its tiles and
 * the 3-D view: whether it is on, each camera's criterion at the playhead, and the scenario's
 * summary.
 */

import { useSyncExternalStore } from "react";

import type { CameraGlare, GlareSummary } from "./glare";

export interface GlareState {
  /** The overlay is shown. */
  on: boolean;
  /** Each camera's criterion at the playhead (empty while off). */
  views: readonly CameraGlare[];
  /** The light the views are of, its frame for drawing. */
  light: string | null;
  /** The cameras in scene order, for their colours. */
  cameras: readonly string[];
  /** Over every capture; `null` while it is computed or off. */
  summary: GlareSummary | null;
  /**
   * The enclosure's walls: `none` without one, `solved` when its kept solve is in the contrast
   * tier, `unsolved` while it is not (the walls are not judged).
   */
  walls: WallsState;
}

export type WallsState = "none" | "solved" | "unsolved";

const KEY = "etendue-studio:reflections";

function load(): boolean {
  try {
    return localStorage.getItem(KEY) === "1";
  } catch {
    return false;
  }
}

let state: GlareState = { on: load(), views: [], light: null, cameras: [], summary: null, walls: "none" };
const listeners = new Set<() => void>();

export const glareStore = {
  get: (): GlareState => state,
  set: (patch: Partial<GlareState>): void => {
    state = { ...state, ...patch };
    if ("on" in patch) {
      try {
        localStorage.setItem(KEY, state.on ? "1" : "0");
      } catch {
        // A browser without storage forgets the toggle.
      }
    }
    listeners.forEach((l) => l());
  },
  subscribe: (l: () => void): (() => void) => {
    listeners.add(l);
    return () => listeners.delete(l);
  },
};

/** The overlay's state, re-rendering on change. */
export function useGlareState(): GlareState {
  return useSyncExternalStore(glareStore.subscribe, glareStore.get, glareStore.get);
}

/** `camera`'s criterion at the playhead while the overlay is on, else `null`. */
export function useCameraGlare(camera: string): CameraGlare | null {
  const s = useGlareState();
  return s.on ? (s.views.find((v) => v.camera === camera) ?? null) : null;
}
