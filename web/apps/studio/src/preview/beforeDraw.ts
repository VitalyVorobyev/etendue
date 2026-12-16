/**
 * Work a scene needs before each draw at a new pose, for both the 3-D view (call it from
 * `useFrame`) and the camera previews (`sharedPreviews.ts` runs it after it applies its sample):
 * geometry that depends on where things are, such as a laser sheet cut where it meets a target.
 * Keyed by the scene's runtime, so a dropped scene takes its hooks with it. A hook is told whose
 * image is drawn: a camera frame's id, or `null` for the 3-D view.
 */

import type { FrameTreeRuntime } from "@vitavision/three";

/** A hook: `view` is the camera whose image is drawn, `null` for the 3-D view. */
export type BeforeDraw = (view: string | null) => void;

const hooks = new WeakMap<FrameTreeRuntime, Set<BeforeDraw>>();

/** Run `fn` before every preview draw of `runtime`'s scene. Returns the unsubscribe function. */
export function onBeforeDraw(runtime: FrameTreeRuntime, fn: BeforeDraw): () => void {
  let set = hooks.get(runtime);
  if (!set) {
    set = new Set();
    hooks.set(runtime, set);
  }
  set.add(fn);
  return () => {
    set.delete(fn);
  };
}

/** Run every hook of `runtime` (its scene's world matrices are current) before drawing `view`'s image. */
export function runBeforeDraw(runtime: FrameTreeRuntime, view: string | null): void {
  for (const fn of hooks.get(runtime) ?? []) fn(view);
}
