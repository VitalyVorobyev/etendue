/**
 * The blur preview of one camera at the playhead: the kernel's `blurField` over its image of the
 * cell's first flat target, and the focus line, recomputed as the playhead, the pose edits and the
 * blur settings change (a 64 × 48 field takes about 9 ms). A kernel at one pixel is asked for on
 * demand. No bake, no render: the kernel's own blur model.
 */

import type { BlurField, BlurKernel, BlurPreview, SceneSpec } from "@etendue/wasm";
import type { Playhead } from "@vitavision/workbench";
import { useCallback, useMemo } from "react";

import type { Baked } from "../../kernel/etendue";
import type { PoseSource } from "../../kernel/posed";
import { useThrottledPlayhead } from "../../kernel/useThrottled";
import { gridFor, sigmaMap, sigmaRange } from "./field";

/** What the preview shows, or why it shows nothing. */
export type BlurView =
  | {
      status: "ready";
      field: BlurField;
      sigma: Float64Array;
      range: { min: number; max: number } | null;
      focus: Float64Array;
    }
  | { status: "unavailable"; reason: string };

/** The cell's first planar target, which the preview is of; null when it has none. */
export function flatTarget(scene: SceneSpec, session: Baked["session"]): string | null {
  for (const t of scene.targets ?? []) {
    try {
      if (session.targetExtent(t.id) !== undefined) return t.id;
    } catch {
      // Not flat: the next one.
    }
  }
  return null;
}

export function useBlurPreview(
  current: Baked,
  poses: PoseSource | null,
  playhead: Playhead,
  camera: string | null,
  settings: BlurPreview | null,
): { view: BlurView | null; kernelAt: (u: number, v: number) => BlurKernel | null } {
  const k = useThrottledPlayhead(playhead, 50);
  const { session } = current;
  const scene = current.loaded.scene;
  const spec = camera === null ? undefined : (scene.cameras ?? []).find((c) => c.id === camera);
  const target = useMemo(() => flatTarget(scene, session), [scene, session]);

  const poseArgs = useMemo(() => {
    const cam = camera === null ? undefined : poses?.pose(camera, k);
    const tgt = target === null ? undefined : poses?.pose(target, k);
    return cam && tgt && target !== null && camera !== null ? { camera, cam, target, tgt } : null;
    // The playhead index stands for the poses it reads.
  }, [poses, k, camera, target]);

  const view = useMemo((): BlurView | null => {
    if (!spec || settings === null) return null;
    if (target === null)
      return { status: "unavailable", reason: "No preview for this target: the cell has no flat one." };
    if (!poseArgs) return { status: "unavailable", reason: "The camera or the target has no pose here." };
    const [w, h] = spec.resolution;
    const { nx, ny } = gridFor(w, h);
    try {
      const field = session.blurField(poseArgs.camera, poseArgs.cam, poseArgs.target, poseArgs.tgt, settings, nx, ny);
      const focus = session.blurFocusLine(poseArgs.camera, poseArgs.cam, poseArgs.target, poseArgs.tgt, settings);
      const sigma = sigmaMap(field);
      return { status: "ready", field, sigma, range: sigmaRange(field, sigma), focus };
    } catch (e) {
      return { status: "unavailable", reason: e instanceof Error ? e.message : String(e) };
    }
  }, [session, spec, settings, target, poseArgs]);

  const kernelAt = useCallback(
    (u: number, v: number): BlurKernel | null => {
      if (!poseArgs || settings === null) return null;
      try {
        return session.blurKernel(poseArgs.camera, poseArgs.cam, poseArgs.target, poseArgs.tgt, settings, u, v);
      } catch {
        return null;
      }
    },
    [session, poseArgs, settings],
  );
  return { view, kernelAt };
}
