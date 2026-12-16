/**
 * Which rendered frame a camera tile shows at the playhead, and what is drawn over it.
 *
 * - **The frame.** The dataset capture nearest the playhead in the open bake (by sample), so a
 *   tile always shows a Blender image when the dataset has one, labelled with its capture and how
 *   far the playhead is from it. A capture the open bake does not have, or whose target the bake
 *   puts elsewhere (a dataset of another scenario), has no frame for this program: the tile says
 *   so rather than show an image of another pose.
 * - **The detections.** The detector's points (`features.json`) against the truth the dataset
 *   holds for the capture (`gt.json`): each matched point's residual as a segment from its true
 *   pixel, magnified ×`scale`; a true point the detector missed as a ring; a detection with no
 *   true point as a dot in the defect tone. In a laser frame, the extracted stripe against the
 *   analytic one. Everything here is drawn from the dataset's files; nothing is recomputed.
 */

import type { BakedSample } from "@etendue/wasm";
import type { MeasurePrimitive } from "@vitavision/stage2d";
import type { Iso3 } from "@vitavision/three";

import type { CaptureEntry, DatasetIndex, ViewMarks } from "../../kernel/renderedDataset";

/** A capture of the open bake: its id and sample. */
export interface BakedCapture {
  id: string;
  k: number;
}

/** The captures of `samples`, in sample order. */
export function bakedCaptures(samples: readonly BakedSample[]): BakedCapture[] {
  const out: BakedCapture[] = [];
  samples.forEach((s, k) => {
    const id = s.capture?.id;
    if (id !== undefined) out.push({ id, k });
  });
  return out;
}

/** The capture of `captures` (sorted by sample) nearest sample `k`; the earlier one on a tie. */
export function nearestCapture(captures: readonly BakedCapture[], k: number): BakedCapture | null {
  if (captures.length === 0) return null;
  let lo = 0;
  let hi = captures.length - 1;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (captures[mid]!.k < k) lo = mid + 1;
    else hi = mid;
  }
  const after = captures[lo]!;
  const before = lo > 0 ? captures[lo - 1]! : null;
  return before && k - before.k <= after.k - k ? before : after;
}

/** The capture before (`-1`) or after (`+1`) sample `k`, if any. */
export function stepCapture(captures: readonly BakedCapture[], k: number, direction: -1 | 1): BakedCapture | null {
  if (direction > 0) return captures.find((c) => c.k > k) ?? null;
  for (let i = captures.length - 1; i >= 0; i--) if (captures[i]!.k < k) return captures[i]!;
  return null;
}

/** Tolerances of a target pose matching the dataset's: 1 µm, and about 1 µrad. */
const SAME_M = 1e-6;
const SAME_DOT = 1 - 1e-12;

/** Whether `pose` is the dataset's target pose at `entry`. */
export function samePose(entry: CaptureEntry, pose: Iso3 | undefined): boolean {
  if (!pose) return false;
  const t = entry.worldSe3Target.translation;
  const q = entry.worldSe3Target.rotation;
  const dt = Math.hypot(t[0] - pose.translation[0], t[1] - pose.translation[1], t[2] - pose.translation[2]);
  const dot = Math.abs(
    q[0] * pose.rotation[0] + q[1] * pose.rotation[1] + q[2] * pose.rotation[2] + q[3] * pose.rotation[3],
  );
  return dt <= SAME_M && dot >= SAME_DOT;
}

/** What a tile shows at the playhead in the Rendered source. */
export type Frame =
  | {
      kind: "image";
      /** The capture shown, its sample in the bake, and the playhead's distance from it. */
      capture: string;
      k: number;
      dt: number;
      url: string;
      /** A render of the playhead's pose ("Render this pose"), not of the dataset. */
      preview?: boolean;
    }
  | { kind: "none"; reason: string; k: number | null };

/** The dataset image of `camera` at `capture` in a target or a laser frame, relative to the dataset. */
export function imagePath(camera: string, capture: string, laser: boolean): string {
  return `images/${camera}/${capture}${laser ? "_laser" : ""}.png`;
}

/**
 * The frame of `camera` at sample `k`: the nearest capture's image, or why there is none.
 * `targetPose(k)` is the bake's pose of the dataset's target; `url` makes an image's URL.
 */
export function frameAt(
  index: DatasetIndex,
  captures: readonly BakedCapture[],
  samples: readonly { t: number }[],
  camera: string,
  k: number,
  laser: boolean,
  targetPose: (k: number) => Iso3 | undefined,
  url: (path: string) => string,
): Frame {
  const near = nearestCapture(captures, k);
  if (!near) return { kind: "none", reason: "The program has no captures", k: null };
  const entry = index.captures.find((c) => c.id === near.id);
  if (!entry) return { kind: "none", reason: `The dataset has no ${near.id}`, k: near.k };
  if (!samePose(entry, targetPose(near.k))) {
    return { kind: "none", reason: `The dataset's ${near.id} is of another pose (another program)`, k: near.k };
  }
  const images = index.images.find((c) => c.camera === camera);
  if (!(laser ? images?.laser : images?.target)?.includes(near.id)) {
    return {
      kind: "none",
      reason: `No ${laser ? "laser-frame " : ""}image of ${camera} at ${near.id}`,
      k: near.k,
    };
  }
  const dt = (samples[k]?.t ?? 0) - (samples[near.k]?.t ?? 0);
  return { kind: "image", capture: near.id, k: near.k, dt, url: url(imagePath(camera, near.id, laser)) };
}

/**
 * The frame of `camera` in a render of the playhead's pose (sample `k`): its one capture, `id`,
 * or why there is none.
 */
export function poseFrameAt(
  index: DatasetIndex,
  id: string,
  camera: string,
  k: number,
  laser: boolean,
  url: (path: string) => string,
): Frame {
  const images = index.images.find((c) => c.camera === camera);
  if (!(laser ? images?.laser : images?.target)?.includes(id)) {
    return { kind: "none", reason: `No ${laser ? "laser-frame " : ""}image of ${camera} in this pose's render`, k };
  }
  return { kind: "image", capture: id, k, dt: 0, url: url(imagePath(camera, id, laser)), preview: true };
}

/** What a tile's header says of its detections. */
export interface DetectionStats {
  /** Detected points, and the true points the camera sees. */
  found: number;
  expected: number;
  /** True points the detector missed. */
  missed: number;
  /** Detections with no true point in view (mislabelled or off the board). */
  stray: number;
  /** The detector's RMS distance of the matched points from the truth (`features.json`). */
  rmsPx: number | null;
}

/** The marks of `view`'s detections with residuals ×`scale`, and their counts. */
export function detectionMarks(view: ViewMarks, scale: number): { marks: MeasurePrimitive[]; stats: DetectionStats } {
  const truth = new Map(view.truth.map((p) => [p.point, p.pixel]));
  const found = new Set<number>();
  const marks: MeasurePrimitive[] = [];
  let stray = 0;
  for (const p of view.detected) {
    const [x, y] = p.pixel;
    const t = truth.get(p.point);
    if (!t) {
      stray++;
      marks.push({ kind: "point", x, y, radius: 3, tone: "defect" });
      continue;
    }
    found.add(p.point);
    marks.push({
      kind: "segment",
      x1: t[0],
      y1: t[1],
      x2: t[0] + (x - t[0]) * scale,
      y2: t[1] + (y - t[1]) * scale,
      tone: "warn",
    });
  }
  for (const [point, [x, y]] of truth) {
    marks.push(
      found.has(point)
        ? { kind: "point", x, y, cross: true, role: "model" }
        : { kind: "circle", cx: x, cy: y, r: 5, tone: "defect" },
    );
  }
  for (const p of view.detected) {
    if (truth.has(p.point)) marks.push({ kind: "point", x: p.pixel[0], y: p.pixel[1], radius: 2, role: "feature" });
  }
  return {
    marks,
    stats: {
      found: view.detected.length,
      expected: view.truth.length,
      missed: view.truth.length - found.size,
      stray,
      rmsPx: view.check && found.size > 0 ? view.check.rms_px : null,
    },
  };
}

/** The analytic stripe (signal) and the extracted one (feature) of `view`. */
export function stripeMarks(view: ViewMarks): MeasurePrimitive[] {
  return [
    ...view.stripeTruth.map(([x, y]): MeasurePrimitive => ({ kind: "point", x, y, radius: 0.6, tone: "signal" })),
    ...view.stripe.map(([x, y]): MeasurePrimitive => ({ kind: "point", x, y, radius: 0.8, role: "feature" })),
  ];
}
