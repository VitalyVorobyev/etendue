/**
 * The mirror-footprint glare criterion (the kernel's `mirrorGlare`): which light and target it is
 * taken for, each camera's view at a sample, the scenario's shares of views passing each tier, and
 * the veil grid as rectangles to draw over an image. In an enclosure whose solve is kept, the
 * walls' light and the veil they mirror enter its contrast tier (given the frames).
 *
 * Geometric, on a clear cover: it ignores the cover's interreflections and the lens's flare.
 */

import type { EtendueScene, Frames, Glare, GlareOptions, SceneSpec } from "@etendue/wasm";
import type { Iso3 } from "@vitavision/three";

/** What the criterion says of itself, wherever it is shown. */
export const GLARE_NOTE = "Geometric criterion; clear cover; ignores inter-reflections and lens flare";

/** Where poses are read: a frame's world pose at sample `k`. */
export type PoseAt = (name: string, k: number) => Iso3 | undefined;

/** The light and the target the criterion is taken for. */
export interface GlareSubject {
  light: string;
  target: string;
}

/**
 * The cell's first light the criterion takes (an annulus or an area light that emits) and its
 * first planar target; `null` when it has none of either.
 */
export function glareSubject(scene: SceneSpec, session: EtendueScene): GlareSubject | null {
  const light = (scene.lights ?? []).find(
    (l) => l.power_w > 0 && (l.shape.type === "annulus" || l.shape.type === "area"),
  );
  const target = (scene.targets ?? []).find((t) => {
    try {
      return session.targetExtent(t.id) !== undefined;
    } catch {
      return false;
    }
  });
  return light && target ? { light: light.id, target: target.id } : null;
}

/** One camera's criterion. */
export interface CameraGlare {
  camera: string;
  glare: Glare;
}

/**
 * Each camera's criterion at sample `k`; a camera the kernel cannot judge is left out. With
 * `frames` (every frame's pose at `k`) an enclosure's solved walls count in the contrast tier.
 */
export function glareAt(
  session: EtendueScene,
  scene: SceneSpec,
  subject: GlareSubject,
  pose: PoseAt,
  k: number,
  options: GlareOptions,
  frames?: Frames,
): CameraGlare[] {
  const light = pose(subject.light, k);
  const target = pose(subject.target, k);
  if (!light || !target) return [];
  return (scene.cameras ?? []).flatMap((c) => {
    const camera = pose(c.id, k);
    if (!camera) return [];
    try {
      return [
        {
          camera: c.id,
          glare: session.mirrorGlare(c.id, camera, subject.target, target, subject.light, light, options, frames),
        },
      ];
    } catch {
      return [];
    }
  });
}

/** The scenario's shares of views (camera × capture, seeing the pattern) passing each tier. */
export interface GlareSummary {
  views: number;
  darkField: number;
  edgeFree: number;
  contrast: number;
  /** The view of the lowest contrast. */
  worst: { camera: string; sample: number; capture: string; contrast: number } | null;
}

/** Fold the views of every capture into a summary. */
export function summarise(
  captures: readonly { sample: number; capture: string; views: CameraGlare[] }[],
): GlareSummary {
  let views = 0;
  let dark = 0;
  let edge = 0;
  let contrast = 0;
  let worst: GlareSummary["worst"] = null;
  for (const c of captures) {
    for (const { camera, glare } of c.views) {
      if (glare.visible_area_m2 <= 0) continue;
      views++;
      if (glare.tiers.dark_field) dark++;
      if (glare.tiers.edge_free) edge++;
      if (glare.tiers.contrast) contrast++;
      const min = glare.contrast_min;
      if (min !== null && (worst === null || min < worst.contrast)) {
        worst = { camera, sample: c.sample, capture: c.capture, contrast: min };
      }
    }
  }
  const share = (n: number) => (views > 0 ? n / views : 0);
  return { views, darkField: share(dark), edgeFree: share(edge), contrast: share(contrast), worst };
}

/**
 * A camera's colour in the overlays, as CSS three.js parses too: hues spread evenly round the
 * wheel in scene order, a categorical scale the design tokens do not have.
 */
export function cameraHue(index: number, count: number): string {
  const hue = Math.round((360 * index) / Math.max(1, count) + 200) % 360;
  return `hsl(${hue}, 70%, 55%)`;
}

/** A run of grid cells of one veil level along a row, in image pixels. */
export interface VeilRun {
  x: number;
  y: number;
  width: number;
  height: number;
  /** The veil's share of the white, quantised to `levels` steps, in `(0, 1]`. */
  level: number;
}

/**
 * The veil grid (`Glare.grid`) as rectangles over an image of `width × height`: per row, runs of
 * cells at one veil level, the level quantised to `levels` steps (cells with no veil are left out).
 */
export function veilRuns(
  grid: { cols: number; rows: number; veil: readonly number[] },
  width: number,
  height: number,
  levels = 8,
): VeilRun[] {
  const out: VeilRun[] = [];
  const [cw, ch] = [width / grid.cols, height / grid.rows];
  for (let j = 0; j < grid.rows; j++) {
    let start = 0;
    let level = 0;
    const flush = (end: number) => {
      if (level > 0 && end > start)
        out.push({ x: start * cw, y: j * ch, width: (end - start) * cw, height: ch, level });
    };
    for (let i = 0; i <= grid.cols; i++) {
      const v = i < grid.cols ? grid.veil[j * grid.cols + i]! : 255;
      const q = v === 255 || v === 0 ? 0 : Math.max(1, Math.round((v / 254) * levels)) / levels;
      if (i === 0) {
        level = q;
        continue;
      }
      if (q !== level) {
        flush(i);
        start = i;
        level = q;
      }
    }
    flush(grid.cols);
  }
  return out;
}
