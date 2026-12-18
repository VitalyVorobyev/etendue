/**
 * The camera wall's state, shared by the wall (which draws the images) and the controls panel
 * (which sets what they show): two stores.
 *
 * - `wallStore`: what the views show. The preferences (the image source, the overlays, the
 *   residual magnification) are remembered across reloads; the camera shown alone is not.
 * - `wallFacts`: what the wall found, published by it for the panel: whether rendered frames can
 *   be read, the rendered dataset's index and the pose render's, whether the cell has a light the
 *   Reflections criterion takes. Never stored.
 */

import type { DatasetIndex } from "../kernel/renderedDataset";
import { createStore, stored, useStore } from "../state/externalStore";

export interface WallPrefs {
  /** Show the rendered frames, when there are any (else the live preview). */
  preferRendered: boolean;
  /** The targets' projected outlines and corners. */
  truth: boolean;
  /** Each laser's projected stripe. */
  stripe: boolean;
  /** The detector's output over the rendered frames. */
  detected: boolean;
  /** The detection residuals' magnification. */
  scale: number;
}

export interface WallState extends WallPrefs {
  /** The camera shown alone, or every camera. */
  focus: string | null;
}

// The image first: what the cameras see; the truth over it on demand.
export const WALL_PREFS: WallPrefs = { preferRendered: true, truth: false, stripe: false, detected: true, scale: 50 };

const KEY = "etendue-studio:simulate-wall";

/** The preferences `raw` (stored JSON) holds, the defaults where it says nothing valid. */
export function parseWallPrefs(raw: unknown): WallPrefs {
  const v = (typeof raw === "object" && raw !== null ? raw : {}) as Partial<Record<keyof WallPrefs, unknown>>;
  const flag = (k: Exclude<keyof WallPrefs, "scale">) => (typeof v[k] === "boolean" ? v[k] : WALL_PREFS[k]);
  return {
    preferRendered: flag("preferRendered"),
    truth: flag("truth"),
    stripe: flag("stripe"),
    detected: flag("detected"),
    scale: typeof v.scale === "number" && Number.isFinite(v.scale) && v.scale > 0 ? v.scale : WALL_PREFS.scale,
  };
}

export const wallStore = createStore<WallState>({ ...parseWallPrefs(stored(KEY)), focus: null }, (s) => {
  const prefs: WallPrefs = {
    preferRendered: s.preferRendered,
    truth: s.truth,
    stripe: s.stripe,
    detected: s.detected,
    scale: s.scale,
  };
  localStorage.setItem(KEY, JSON.stringify(prefs));
});

/** The wall's state, re-rendering on change. */
export function useWall(): WallState {
  return useStore(wallStore);
}

export interface WallFacts {
  /** The cell's rendered dataset is open (whether or not its index has read). */
  hasSource: boolean;
  /** Rendered frames can be read: a dataset's index, or a pose render's. */
  readable: boolean;
  /** The wall shows rendered frames. */
  rendering: boolean;
  /** The frames shown were detected (the target's points, or in a laser frame the stripe). */
  detector: boolean;
  index: DatasetIndex | null;
  /** A render of one pose, and whether sample `k` is at it. */
  pose: { index: DatasetIndex; at: (k: number) => boolean } | null;
  /** The cell has a light and a target the Reflections criterion takes. */
  glareLight: boolean;
}

export const NO_FACTS: WallFacts = {
  hasSource: false,
  readable: false,
  rendering: false,
  detector: false,
  index: null,
  pose: null,
  glareLight: false,
};

export const wallFacts = createStore<WallFacts>(NO_FACTS);

/** What the wall found, re-rendering on change. */
export function useWallFacts(): WallFacts {
  return useStore(wallFacts);
}
