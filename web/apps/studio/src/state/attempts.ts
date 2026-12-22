/**
 * The attempts at the open cell's image: each render of a pose, and each detection of one again
 * with other settings. An attempt keeps what it was made with and what the detector found, so a
 * change of the scene or of a setting is compared with what was there before. The images are in
 * scratch folders (`slot`), reused once no kept attempt shows them.
 */

import type { Dataset, DetectorSection } from "../kernel/native";
import type { CaptureMarks } from "../kernel/renderedDataset";
import type { RenderedSource } from "../simulate/rendered/source";

export interface Attempt {
  /** Counted from 1 for the cell. */
  n: number;
  /** The cell it is of (its scene file, else its label). */
  cell: string;
  dataset: Dataset;
  /** Its images and marks, read when it was made: a later detection rewrites the folder's. */
  source: RenderedSource;
  /** The scratch folder's number. */
  slot: number;
  /** The joint positions it was rendered at, per robot in the bake's order. */
  joints: number[][];
  /** The studio's generation it was rendered of: after an edit it shows the cell before the change. */
  generation: number;
  /** The cameras rendered; every one if empty. */
  cameras: string[];
  /** Its light and exposure (`lightKey`): a change of them may show without a render. */
  light: string;
  /** What the detector found, by camera. */
  found: Readonly<Record<string, Found>>;
  /** What it was made with, by name, in the words the studio shows. */
  settings: Readonly<Record<string, string>>;
  /** The detector's settings; null for etendue's own. */
  detector: DetectorSection | null;
}

/** Attempts kept. */
export const KEEP = 12;

/** `attempts` with `next` added, the oldest dropped past {@link KEEP}; another cell's are dropped. */
export function withAttempt(attempts: readonly Attempt[], next: Attempt): Attempt[] {
  return [...attempts.filter((a) => a.cell === next.cell), next].slice(-KEEP);
}

/** The number of the next attempt at `cell`. */
export function nextNumber(attempts: readonly Attempt[], cell: string): number {
  return attempts.reduce((n, a) => (a.cell === cell ? Math.max(n, a.n) : n), 0) + 1;
}

/** A scratch folder no kept attempt at `cell` shows once a new one is added. */
export function freeSlot(attempts: readonly Attempt[], cell: string): number {
  const kept = attempts.filter((a) => a.cell === cell).slice(-(KEEP - 1));
  const used = new Set(kept.map((a) => a.slot));
  let slot = 0;
  while (used.has(slot)) slot++;
  return slot;
}

/** What the detector found in one image, or over several. */
export interface Found {
  /** Detected points that are the target's, of the {@link Found.inView} the image shows. */
  matched: number;
  inView: number;
  /** The RMS distance of the matched points from the truth, pixels; null when none matched. */
  rmsPx: number | null;
}

/** What was found in each camera's image of a pose, against the points that image shows. */
export function foundIn(marks: Pick<CaptureMarks, "views"> | null, cameras: readonly string[]): Record<string, Found> {
  const out: Record<string, Found> = {};
  for (const v of marks?.views ?? []) {
    if (cameras.length > 0 && !cameras.includes(v.camera)) continue;
    const truth = new Set(v.truth.map((p) => p.point));
    const matched = v.detected.filter((p) => truth.has(p.point)).length;
    out[v.camera] = { matched, inView: truth.size, rmsPx: matched > 0 && v.check ? v.check.rms_px : null };
  }
  return out;
}

/** The figures of `attempt` over its cameras, or `camera`'s alone. */
export function foundOf(attempt: Pick<Attempt, "found">, camera: string | null = null): Found {
  let matched = 0;
  let inView = 0;
  let squares = 0;
  for (const [id, f] of Object.entries(attempt.found)) {
    if (camera !== null && id !== camera) continue;
    matched += f.matched;
    inView += f.inView;
    squares += f.matched * (f.rmsPx ?? 0) ** 2;
  }
  return { matched, inView, rmsPx: matched > 0 ? Math.sqrt(squares / matched) : null };
}

/** The names of the settings `before` and `after` differ in, in `after`'s order. */
export function differing(before: Attempt["settings"], after: Attempt["settings"]): string[] {
  const names = [...Object.keys(after), ...Object.keys(before).filter((k) => !(k in after))];
  return names.filter((k) => before[k] !== after[k]);
}

/** What `after` was made with that `before` was not: `power 4 W → 6 W`. */
export function differences(before: Attempt["settings"], after: Attempt["settings"]): string[] {
  return differing(before, after).map((k) => `${k} ${before[k] ?? "none"} → ${after[k] ?? "none"}`);
}
