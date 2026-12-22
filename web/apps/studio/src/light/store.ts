/**
 * The calib-light server as the studio knows it (ADR 0014): its state, asked of the shell, and
 * the settings that find it (the executable, and the folder of its pages when the build does not
 * carry them), remembered across sessions. The Light workspace and the controls panel's
 * Predicted rows share it. In a browser there is no shell: a server is given by
 * `VITE_CALIB_LIGHT_URL`, or there is none.
 */

import { invoke } from "@tauri-apps/api/core";

import { isTauri, normalize } from "../io/tauri";
import { createStore, stored, useStore } from "../state/externalStore";
import { type ServerStatus, browserServer } from "./calibLight";

export interface LightState {
  /** As the shell last reported it; null until asked. */
  status: ServerStatus | null;
  /** What the studio is waiting for. */
  busy: "checking" | "starting" | "stopping" | null;
  /** The server's executable (empty: as found, `$ETENDUE_CALIB_LIGHT` or on `PATH`). */
  exe: string;
  /** calib-light's built pages (`web/dist`) for a server built without them (empty: its own). */
  pages: string;
  /** Why the last request to the shell failed. */
  error: string | null;
}

const KEY = "etendue-studio:calib-light";

/** The settings in `raw` (stored JSON); anything else is no setting. */
export function parseSettings(raw: unknown): Pick<LightState, "exe" | "pages"> {
  const v = (typeof raw === "object" && raw !== null ? raw : {}) as Record<string, unknown>;
  return { exe: typeof v.exe === "string" ? v.exe : "", pages: typeof v.pages === "string" ? v.pages : "" };
}

export const lightStore = createStore<LightState>(
  { status: null, busy: null, error: null, ...parseSettings(stored(KEY)) },
  (s) => localStorage.setItem(KEY, JSON.stringify({ exe: s.exe, pages: s.pages })),
);

export const useLight = (): LightState => useStore(lightStore);

/** The server a browser build is given, if any. */
export const BROWSER_SERVER = browserServer(import.meta.env.VITE_CALIB_LIGHT_URL as string | undefined);

/** Whether the Light workspace exists here: the desktop app, or a browser given a server. */
export function lightAvailable(): boolean {
  return isTauri() || BROWSER_SERVER !== null;
}

/** The address of the running server, if one runs (or a browser was given one). */
export function serverUrl(state: LightState): string | null {
  if (!isTauri()) return BROWSER_SERVER;
  return state.status?.state === "running" ? state.status.url : null;
}

const setting = (s: string): string | null => (s.trim() === "" ? null : s.trim());

async function ask(busy: LightState["busy"], call: () => Promise<ServerStatus>): Promise<void> {
  if (!isTauri() || lightStore.get().busy === "starting") return;
  lightStore.set({ busy, error: null });
  try {
    lightStore.set({ status: await call(), busy: null });
  } catch (e) {
    lightStore.set({ busy: null, error: String(e) });
  }
}

/** Ask the shell for the server's state. */
export function refreshServer(): Promise<void> {
  return ask("checking", () => invoke<ServerStatus>("calib_light_status", { exe: setting(lightStore.get().exe) }));
}

/** Start the server (the running one if the shell started it already). */
export function startServer(): Promise<void> {
  const { exe, pages } = lightStore.get();
  return ask("starting", () => invoke<ServerStatus>("calib_light_start", { exe: setting(exe), pages: setting(pages) }));
}

/** Stop the server the shell started. */
export function stopServer(): Promise<void> {
  return ask("stopping", () => invoke<ServerStatus>("calib_light_stop", { exe: setting(lightStore.get().exe) }));
}

/** Set where the server is found (ask again with `refreshServer` once the edit is done). */
export function setSettings(patch: Partial<Pick<LightState, "exe" | "pages">>): void {
  lightStore.set(patch);
}

/** Choose the executable (or, with `directory`, the pages folder) in the shell's dialog. */
export async function pickSetting(directory: boolean): Promise<void> {
  const picked = await invoke<string | null>("calib_light_pick", { directory });
  if (!picked) return;
  setSettings(directory ? { pages: normalize(picked) } : { exe: normalize(picked) });
  await refreshServer();
}
