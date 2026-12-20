/**
 * Compute the Reflections overlay while it is on: each camera's criterion at the playhead (with
 * the veil grid, as the playhead moves and the scene changes), and over every capture the
 * scenario's summary (in slices, after the cell settles), with an enclosure's solved walls in the
 * contrast tier. Results go to `glareStore`.
 */

import type { Playhead } from "@vitavision/workbench";
import { useEffect, useMemo } from "react";

import type { Baked } from "../../kernel/etendue";
import type { PoseSource } from "../../kernel/posed";
import { useThrottledPlayhead } from "../../kernel/useThrottled";
import { enclosed, framesFrom, useCellState } from "../../lighting/cellLight";
import { type CameraGlare, glareAt, glareSubject, summarise } from "./glare";
import { glareStore, useGlareState } from "./store";

/** The playhead's view: the veil sampled on 64 columns, kept for the tiles. */
const LIVE = { keep_grid: true, grid_cols: 64 } as const;
/** The summary's views: sampled as the playhead's (so the worst reads the same), no grid kept. */
const SUMMARY = { grid_cols: LIVE.grid_cols } as const;
/** Captures per slice of the summary, between which the page may draw. */
const SLICE = 8;

/** Whether the cell has a light and a target the criterion takes. */
export function useGlare(current: Baked, poses: PoseSource | null, playhead: Playhead): boolean {
  const { on } = useGlareState();
  const k = useThrottledPlayhead(playhead, 50);
  const { session, baked } = current;
  const scene = current.loaded.scene;
  const subject = useMemo(() => glareSubject(scene, session), [scene, session]);
  const cameras = useMemo(() => (scene.cameras ?? []).map((c) => c.id), [scene]);
  const cell = useCellState();
  const inCell = enclosed(scene);
  const walls = !inCell ? "none" : cell.solve !== null && !cell.pending ? "solved" : "unsolved";
  // Every frame's pose at a sample, for the walls (only in an enclosure).
  const framesAtK = useMemo(
    () =>
      inCell && poses
        ? (at: number) => framesFrom(baked.frames, (name, i) => poses.pose(name, i), at)
        : () => undefined,
    [inCell, poses, baked],
  );

  useEffect(() => {
    if (!on || !subject || !poses) {
      glareStore.set({ views: [], light: null, cameras });
      return;
    }
    const views = glareAt(session, scene, subject, (name, at) => poses.pose(name, at), k, LIVE, framesAtK(k));
    glareStore.set({ views, light: subject.light, cameras });
    // `cell.version` re-reads the session's kept solve.
  }, [on, subject, poses, session, scene, k, cameras, framesAtK, cell.version]);

  useEffect(() => {
    if (!on || !subject || !poses) {
      glareStore.set({ summary: null });
      return;
    }
    const samples = baked.samples.flatMap((s, i) => (s.capture ? [{ sample: i, capture: s.capture.id }] : []));
    const done: { sample: number; capture: string; views: CameraGlare[] }[] = [];
    let next = 0;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const step = () => {
      const end = Math.min(samples.length, next + SLICE);
      for (; next < end; next++) {
        const c = samples[next]!;
        done.push({
          ...c,
          views: glareAt(
            session,
            scene,
            subject,
            (name, at) => poses.pose(name, at),
            c.sample,
            SUMMARY,
            framesAtK(c.sample),
          ),
        });
      }
      if (next < samples.length) timer = setTimeout(step, 0);
      else glareStore.set({ summary: summarise(done) });
    };
    glareStore.set({ summary: null });
    // Let a burst of edits settle first.
    timer = setTimeout(step, 250);
    return () => {
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [on, subject, poses, session, scene, baked, framesAtK, cell.version]);

  useEffect(() => glareStore.set({ walls }), [walls]);

  useEffect(() => () => glareStore.set({ views: [], summary: null, light: null }), []);
  return subject !== null;
}
