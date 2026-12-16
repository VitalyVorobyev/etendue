/**
 * The camera the pointer is over on the camera wall (`CameraGrid`), so the 3-D view can
 * emphasise that camera's laser: the one laser that fires while the camera takes its laser image.
 */

import { useSyncExternalStore } from "react";

let hovered: string | null = null;
const listeners = new Set<() => void>();

/** Note that the pointer is over `camera`'s tile (`null`: over none). */
export function setWallHover(camera: string | null): void {
  if (camera === hovered) return;
  hovered = camera;
  listeners.forEach((l) => l());
}

function subscribe(l: () => void): () => void {
  listeners.add(l);
  return () => listeners.delete(l);
}

const get = () => hovered;

/** The camera the pointer is over on the wall, re-rendering on change. */
export function useWallHover(): string | null {
  return useSyncExternalStore(subscribe, get, get);
}
