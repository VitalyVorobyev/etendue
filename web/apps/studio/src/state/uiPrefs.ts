import { lightAvailable } from "../light/store";
import type { Mode } from "../panels/Header";
import type { SimulateSource } from "../simulate/Workspace";

const MODE_KEY = "etendue-studio:mode";
export const LIBRARY_TAB_KEY = "etendue-studio:library-tab";

const LIBRARY_TABS = ["components", "head", "rig", "stations"] as const;
export type LibraryTab = (typeof LIBRARY_TABS)[number];
/** Whether the Motion dock (jog, teach, program) is open under the Cell workspace's 3-D view. */
export type CellDock = "none" | "motion";
/** What the right side of the Cell workspace shows (`shell/CellSide.tsx`). */
export type CellTab = "element" | "image";

export function isLibraryTab(v: unknown): v is LibraryTab {
  return LIBRARY_TABS.some((t) => t === v);
}

export function storedLibraryTab(): LibraryTab {
  try {
    const t = localStorage.getItem(LIBRARY_TAB_KEY);
    if (isLibraryTab(t)) return t;
  } catch {
    // Storage may be unavailable.
  }
  return "components";
}

export function rememberMode(mode: Mode): void {
  try {
    localStorage.setItem(MODE_KEY, mode);
  } catch {
    // Remembering the workspace is a convenience.
  }
}

export function rememberLibraryTab(tab: LibraryTab): void {
  try {
    localStorage.setItem(LIBRARY_TAB_KEY, tab);
  } catch {
    // Storage may be unavailable.
  }
}

export interface InitialState {
  mode: Mode;
  libraryTab: LibraryTab;
  dock: CellDock;
  source: SimulateSource;
}

/**
 * What `?mode=` or the last session asks for. The names of the workspaces before Cell and Evaluate
 * (`scene`, `images`, `simulate`, `dataset`, …) still open what took their place.
 */
export function parseInitialState(): InitialState {
  let raw: string | null = null;
  try {
    raw = new URLSearchParams(window.location.search).get("mode") ?? localStorage.getItem(MODE_KEY);
  } catch {
    raw = null;
  }
  const cell: InitialState = { mode: "cell", libraryTab: "components", dock: "none", source: "synthetic" };
  switch (raw) {
    case "projects":
      return { ...cell, mode: "projects" };
    case "optics":
      return { ...cell, mode: "library", libraryTab: "head" };
    case "rigs":
      return { ...cell, mode: "library", libraryTab: "rig" };
    case "library":
      return { ...cell, mode: "library", libraryTab: storedLibraryTab() };
    case "motion":
      return { ...cell, dock: "motion" };
    case "evaluate":
    case "simulate":
    case "dataset":
      return { ...cell, mode: "evaluate" };
    case "real":
      return { ...cell, mode: "evaluate", source: "real" };
    case "light":
      return lightAvailable() ? { ...cell, mode: "light" } : cell;
    default:
      return cell;
  }
}
