/**
 * Compute the light field at the playhead (`lightField.ts`) as the playhead moves, the scene
 * changes or the cell's solve lands; results go to `lightFieldStore`.
 */

import type { Playhead } from "@vitavision/workbench";
import { useEffect } from "react";

import type { Baked } from "../../kernel/etendue";
import type { PoseSource } from "../../kernel/posed";
import { useThrottledPlayhead } from "../../kernel/useThrottled";
import { framesFrom, useCellState } from "../../lighting/cellLight";
import { lightFieldStore } from "./lightField";

export function useLightField(current: Baked, poses: PoseSource | null, playhead: Playhead): void {
  const k = useThrottledPlayhead(playhead, 50);
  const { session, baked } = current;
  const scene = current.loaded.scene;
  const { version } = useCellState();
  useEffect(() => {
    if (!poses || (scene.targets ?? []).length === 0) {
      lightFieldStore.set({ views: [], cell: null });
      return;
    }
    try {
      const field = session.lightField(framesFrom(baked.frames, (name, at) => poses.pose(name, at), k));
      lightFieldStore.set({ views: field.views, cell: field.cell });
    } catch {
      // A frame without a pose mid-edit: the read-out waits for the next bake.
      lightFieldStore.set({ views: [], cell: null });
    }
    // `version` re-reads the session's kept solve.
  }, [session, baked, scene, poses, k, version]);
  useEffect(() => () => lightFieldStore.set({ views: [], cell: null }), []);
}
