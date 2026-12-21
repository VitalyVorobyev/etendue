/**
 * The bounds of the parts' loaded meshes, each in its part's frame, for the 3-D view's floor: a
 * machine frame or a pedestal reaches below the robot's base, and the floor belongs under it
 * (`panels/Viewport.tsx`). `PartMeshes.tsx` reports a mesh when it loads and withdraws it when it
 * goes. Display only.
 */

import { useSyncExternalStore } from "react";

/** An axis-aligned box: its lowest and highest corner. */
export interface PartBox {
  min: [number, number, number];
  max: [number, number, number];
}

type Iso = { rotation: readonly number[]; translation: readonly number[] };

let boxes: ReadonlyMap<string, PartBox> = new Map();
const listeners = new Set<() => void>();

/** Record `box` as part `id`'s mesh bounds (null: it has none, or is gone). */
export function reportPartBox(id: string, box: PartBox | null): void {
  const next = new Map(boxes);
  if (box) next.set(id, box);
  else if (!next.delete(id)) return;
  boxes = next;
  listeners.forEach((l) => l());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

/** The parts' mesh bounds, by part id; a new map on every change. */
export function usePartBoxes(): ReadonlyMap<string, PartBox> {
  return useSyncExternalStore(
    subscribe,
    () => boxes,
    () => boxes,
  );
}

/** `p` rotated by the unit quaternion `[x, y, z, w]`. */
function rotate(q: readonly number[], p: readonly number[]): [number, number, number] {
  const [x, y, z, w] = q as [number, number, number, number];
  const [px, py, pz] = p as [number, number, number];
  // t = 2 q × p; p' = p + w t + q × t
  const tx = 2 * (y * pz - z * py);
  const ty = 2 * (z * px - x * pz);
  const tz = 2 * (x * py - y * px);
  return [px + w * tx + (y * tz - z * ty), py + w * ty + (z * tx - x * tz), pz + w * tz + (x * ty - y * tx)];
}

/** The world corners of the parts' boxes, each placed at its frame's pose in `frames`. */
export function partCorners(
  parts: ReadonlyMap<string, PartBox>,
  frames: Readonly<Record<string, Iso>>,
): [number, number, number][] {
  const corners: [number, number, number][] = [];
  for (const [id, { min, max }] of parts) {
    const pose = frames[id];
    if (!pose) continue;
    for (let c = 0; c < 8; c++) {
      const r = rotate(pose.rotation, [c & 1 ? max[0] : min[0], c & 2 ? max[1] : min[1], c & 4 ? max[2] : min[2]]);
      corners.push([r[0] + pose.translation[0]!, r[1] + pose.translation[1]!, r[2] + pose.translation[2]!]);
    }
  }
  return corners;
}

/**
 * The lowest point (world z) of the parts' boxes, each placed at its frame's pose in `frames`;
 * null when no part with a box has a pose.
 */
export function lowestPart(parts: ReadonlyMap<string, PartBox>, frames: Readonly<Record<string, Iso>>): number | null {
  const corners = partCorners(parts, frames);
  return corners.length > 0 ? Math.min(...corners.map((c) => c[2])) : null;
}
