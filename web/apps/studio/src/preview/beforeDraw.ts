/**
 * Work a scene needs before each draw at a new pose, for both the 3-D view (call it from
 * `useFrame`) and the camera previews (`sharedPreviews.ts` runs it after it applies its sample):
 * geometry that depends on where things are, such as a laser sheet cut where it meets a target.
 * Keyed by the scene's runtime, so a dropped scene takes its hooks with it.
 */

import type { FrameTreeRuntime } from "@vitavision/three";

const hooks = new WeakMap<FrameTreeRuntime, Set<() => void>>();

/** Run `fn` before every preview draw of `runtime`'s scene. Returns the unsubscribe function. */
export function onBeforeDraw(runtime: FrameTreeRuntime, fn: () => void): () => void {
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

/** Run every hook of `runtime` (its scene's world matrices are current). */
export function runBeforeDraw(runtime: FrameTreeRuntime): void {
  for (const fn of hooks.get(runtime) ?? []) fn();
}
