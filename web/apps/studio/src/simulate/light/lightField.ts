/**
 * The light field at the playhead (P30, the kernel's `lightField`): per camera, the light on the
 * target it sees best and what it sees of it, for the camera tiles' read-out. In an enclosure the
 * walls count once the cell is solved (`lighting/cellLight.ts`).
 */

import type { LightField, LightFieldView } from "@etendue/wasm";

import { createStore, useStore } from "../../state/externalStore";

export interface LightFieldState {
  /** Each camera's view of each planar target at the playhead. */
  views: readonly LightField[];
  /** Whether the walls are in it (`null`: not computed). */
  cell: LightFieldView["cell"] | null;
}

export const lightFieldStore = createStore<LightFieldState>({ views: [], cell: null });

/** The light field's state, re-rendering on change. */
export function useLightFieldState(): LightFieldState {
  return useStore(lightFieldStore);
}

/** `camera`'s view of the target it sees most of (the most image cells); `null` when it sees none. */
export function bestView(views: readonly LightField[], camera: string): LightField | null {
  let best: LightField | null = null;
  for (const v of views) {
    if (v.camera !== camera || !v.view) continue;
    if (!best || v.view.samples > best.view!.samples) best = v;
  }
  return best;
}

/** The share of the target's median irradiance its walls give, in `[0, 1]`; `null` with none. */
export function wallsShare(field: LightField): number | null {
  const e = field.view?.irradiance;
  if (!e || !(e.total.median > 0)) return null;
  return Math.min(1, Math.max(0, e.walls.median / e.total.median));
}
