import { lightAvailable } from "../light/store";
import type { Mode } from "../panels/Header";
import type { SimulateSource } from "../simulate/Workspace";

const MODE_KEY = "etendue-studio:mode";
export const LIBRARY_TAB_KEY = "etendue-studio:library-tab";

export type LibraryTab = "components" | "head" | "rig" | "stations";
export type SceneDock = "none" | "images" | "motion";

export function storedLibraryTab(): LibraryTab {
  try {
    const t = localStorage.getItem(LIBRARY_TAB_KEY);
    if (t === "components" || t === "head" || t === "rig" || t === "stations") return t;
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

export function parseInitialState(): {
  mode: Mode;
  libraryTab: LibraryTab;
  sceneDock: SceneDock;
  simSource: SimulateSource;
} {
  let raw: string | null = null;
  try {
    raw = new URLSearchParams(window.location.search).get("mode") ?? localStorage.getItem(MODE_KEY);
  } catch {
    raw = null;
  }
  switch (raw) {
    case "projects":
      return { mode: "projects", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
    case "optics":
      return { mode: "library", libraryTab: "head", sceneDock: "none", simSource: "synthetic" };
    case "rigs":
      return { mode: "library", libraryTab: "rig", sceneDock: "none", simSource: "synthetic" };
    case "library":
      return { mode: "library", libraryTab: storedLibraryTab(), sceneDock: "none", simSource: "synthetic" };
    case "motion":
      return { mode: "scene", libraryTab: "components", sceneDock: "motion", simSource: "synthetic" };
    case "images":
      return { mode: "scene", libraryTab: "components", sceneDock: "images", simSource: "synthetic" };
    case "dataset":
      return { mode: "simulate", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
    case "real":
      return { mode: "simulate", libraryTab: "components", sceneDock: "none", simSource: "real" };
    case "simulate":
      return { mode: "simulate", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
    case "light":
      return {
        mode: lightAvailable() ? "light" : "scene",
        libraryTab: "components",
        sceneDock: "none",
        simSource: "synthetic",
      };
    default:
      return { mode: "scene", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
  }
}
