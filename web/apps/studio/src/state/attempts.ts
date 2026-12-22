/**
 * The attempts at the open cell's image: each render of a pose, and each detection of one again
 * with other settings. An attempt keeps what it was made with and what the detector found, so a
 * change of the scene or of a setting is compared with what was there before. The images are in
 * scratch folders (`slot`), reused once no kept attempt shows them.
 */

import type { CameraSummary, Dataset, DetectorSection } from "../kernel/native";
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

/** What the detector found over an attempt's rendered cameras. */
export interface Found {
  matched: number;
  visible: number;
  /** The RMS distance of the matched points from the truth, pixels; null when none matched. */
  rmsPx: number | null;
}

/** The figures of `attempt`, over `camera` alone when given. */
export function foundOf(attempt: Pick<Attempt, "dataset" | "cameras">, camera: string | null = null): Found {
  const of = (c: CameraSummary) =>
    (attempt.cameras.length === 0 || attempt.cameras.includes(c.camera)) && (camera === null || c.camera === camera);
  let matched = 0;
  let visible = 0;
  let squares = 0;
  for (const c of attempt.dataset.detection.filter(of)) {
    matched += c.matched;
    visible += c.visible;
    squares += c.matched * c.rms_px ** 2;
  }
  return { matched, visible, rmsPx: matched > 0 ? Math.sqrt(squares / matched) : null };
}

/** What `after` was made with that `before` was not: `power 4 W → 6 W`, in `after`'s order. */
export function differences(before: Attempt["settings"], after: Attempt["settings"]): string[] {
  const names = [...Object.keys(after), ...Object.keys(before).filter((k) => !(k in after))];
  return names.filter((k) => before[k] !== after[k]).map((k) => `${k} ${before[k] ?? "none"} → ${after[k] ?? "none"}`);
}
