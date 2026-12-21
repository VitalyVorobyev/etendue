/**
 * The 3-D view's explanatory aids, all off by default and drawn in the view only (never in a
 * camera preview, never in the scene document):
 * - `annotations`: leader-line labels on the cell's named parts, lights (with their power), rigs,
 *   targets and robots (`scene/Annotations.tsx`);
 * - `section`: the cell cut by a vertical plane through the rig's axis, the half toward the eye
 *   taken away (`scene/SectionView.tsx`);
 * - `envelope`: a service keep-out drawn as a translucent cylinder of `envelopeRadius` (m) about
 *   each fixed rig's axis, open above, where a sensor head is lifted out and put back
 *   (`scene/ServiceEnvelope.tsx`). The scene states no keep-out: the radius is the view's setting.
 */

import { useSyncExternalStore } from "react";

export interface ViewAids {
  annotations: boolean;
  section: boolean;
  envelope: boolean;
  envelopeRadius: number;
}

export const DEFAULT_AIDS: ViewAids = { annotations: false, section: false, envelope: false, envelopeRadius: 0.15 };

let aids: ViewAids = DEFAULT_AIDS;
const listeners = new Set<() => void>();

/** Change some of the aids; an envelope radius is kept within 20 mm .. 1 m. */
export function setViewAids(change: Partial<ViewAids>): void {
  const next = { ...aids, ...change };
  next.envelopeRadius = Math.min(1, Math.max(0.02, Number.isFinite(next.envelopeRadius) ? next.envelopeRadius : 0.15));
  aids = next;
  for (const l of listeners) l();
}

export function viewAids(): ViewAids {
  return aids;
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

export function useViewAids(): ViewAids {
  return useSyncExternalStore(subscribe, viewAids, viewAids);
}
