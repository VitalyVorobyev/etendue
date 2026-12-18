/**
 * Compute the Reflections overlay while it is on: each camera's criterion at the playhead (with
 * the veil grid, as the playhead moves and the scene changes), and over every capture the
 * scenario's summary (in slices, after the cell settles). Results go to `glareStore`.
 */

import type { Playhead } from "@vitavision/workbench";
import { useEffect, useMemo } from "react";

import type { Baked } from "../../kernel/etendue";
import type { PoseSource } from "../../kernel/posed";
import { useThrottledPlayhead } from "../../kernel/useThrottled";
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

  useEffect(() => {
    if (!on || !subject || !poses) {
      glareStore.set({ views: [], light: null, cameras });
      return;
    }
    const views = glareAt(session, scene, subject, (name, at) => poses.pose(name, at), k, LIVE);
    glareStore.set({ views, light: subject.light, cameras });
  }, [on, subject, poses, session, scene, k, cameras]);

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
          views: glareAt(session, scene, subject, (name, at) => poses.pose(name, at), c.sample, SUMMARY),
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
  }, [on, subject, poses, session, scene, baked]);

  const enclosure = (scene.enclosures ?? []).length > 0;
  useEffect(() => glareStore.set({ enclosure }), [enclosure]);

  useEffect(() => () => glareStore.set({ views: [], summary: null, light: null }), []);
  return subject !== null;
}
