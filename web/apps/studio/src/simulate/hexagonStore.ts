/**
 * Whether the laser hexagon inset is open (`LaserHexagon.tsx`), and whether the cell has one to
 * show: the inset sits in the split with the cameras, its toggle in the 3-D view's bar (`panels/Viewport.tsx`).
 */

import { createStore, useStore } from "../state/externalStore";

export interface HexagonState {
  /** The inset is shown (the default). */
  open: boolean;
  /** The cell at the playhead has a laser hexagon to show. */
  available: boolean;
}

export const hexagonStore = createStore<HexagonState>({ open: true, available: false });

/** The inset's state, re-rendering on change. */
export function useHexagon(): HexagonState {
  return useStore(hexagonStore);
}
