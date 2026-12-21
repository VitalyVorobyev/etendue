/**
 * calib-light as a service (ADR 0014): the server's state as the shell reports it
 * (`src-tauri/src/calib_light`), the address of its pages for the Light workspace's frame, and
 * the answer of its `POST /api/cell/score` as the Simulate panel shows it. Pure: no I/O here.
 */

/** The server as the shell reports it (`calib_light::Status`). */
export type ServerStatus =
  | { state: "not_found"; tried: string[]; message: string }
  | { state: "wrong_version"; exe: string; version: string; range: string }
  | { state: "stopped"; exe: string; version: string; range: string | null }
  | { state: "starting"; exe: string; version: string; url: string }
  | { state: "running"; exe: string; version: string; range: string | null; url: string; pages: boolean }
  | { state: "failed"; exe: string; message: string };

/** The calib-light tab the Light workspace opens on. */
export const STATION_TAB = "station";

/**
 * The address of calib-light's pages at `url` (the server's root), opened on its `tab`
 * (`?tab=station`, the deep link calib-light's app reads).
 */
export function frameUrl(url: string, tab = STATION_TAB): string {
  const base = new URL(url.endsWith("/") ? url : `${url}/`);
  base.searchParams.set("tab", tab);
  return base.toString();
}

/**
 * A server given to a browser build (`VITE_CALIB_LIGHT_URL`): its address if it is an http(s)
 * URL, else null (the workspace is then absent from a browser).
 */
export function browserServer(value: string | undefined): string | null {
  if (!value) return null;
  try {
    const url = new URL(value);
    return url.protocol === "http:" || url.protocol === "https:" ? url.toString().replace(/\/+$/, "") : null;
  } catch {
    return null;
  }
}

/** A share found: markers expected found among the wholly visible ones. */
export interface Found {
  found: number;
  whole: number;
  /** `found / whole`; null with no marker wholly in view. */
  share: number | null;
}

/** calib-light's prediction for the open cell, as the Simulate panel shows it. */
export interface Predicted {
  /** Over every view of every capture: the server's `expected_yield`. */
  overall: Found;
  /** Per capture (the scenario's captures in order), its cameras pooled. */
  captures: (Found & { capture: number })[];
  /** Per camera, its captures pooled. */
  cameras: (Found & { camera: string })[];
  /** Views (capture × camera) the predictor expects to lose (under 80 % of ≥ 20 markers found). */
  viewsLost: number;
  /** Where the cell leaves the region the model was validated in, in calib-light's words. */
  outsideValidated: string[];
  /** What reading the cell approximated or left out, in calib-light's words. */
  notes: string[];
  /** How long the server took, ms. */
  ms: number;
}

const ratio = (found: number, whole: number): Found => ({ found, whole, share: whole > 0 ? found / whole : null });

const num = (v: unknown, what: string): number => {
  if (typeof v !== "number" || !Number.isFinite(v)) throw new Error(`calib-light's answer: ${what} is not a number`);
  return v;
};

/** Add `found` of `whole` to `key`'s sums in `sums`. */
function add<K>(sums: Map<K, [number, number]>, key: K, found: number, whole: number): void {
  const [f, w] = sums.get(key) ?? [0, 0];
  sums.set(key, [f + found, w + whole]);
}

const strings = (v: unknown): string[] => (Array.isArray(v) ? v.filter((s): s is string => typeof s === "string") : []);

/**
 * The prediction in calib-light's `POST /api/cell/score` answer
 * (`{score, views, solve_ms, predict_ms, outside_validated, notes}`).
 *
 * @throws If the answer is not of that shape.
 */
export function mapScore(answer: unknown): Predicted {
  if (typeof answer !== "object" || answer === null) throw new Error("calib-light's answer is not an object");
  const a = answer as Record<string, unknown>;
  const score = a.score as Record<string, unknown> | undefined;
  if (typeof score !== "object" || score === null || !Array.isArray(a.views)) {
    throw new Error("calib-light's answer has no score or views");
  }
  const byCapture = new Map<number, [number, number]>();
  const byCamera = new Map<string, [number, number]>();
  let found = 0;
  for (const v of a.views as unknown[]) {
    const view = v as { pose?: unknown; prediction?: Record<string, unknown> };
    const pose = num(view.pose, "a view's pose");
    const p = view.prediction ?? {};
    const camera = typeof p.camera === "string" ? p.camera : "?";
    const f = num(p.expected_found, "a view's expected_found");
    const w = num(p.whole, "a view's whole");
    found += f;
    add(byCapture, pose, f, w);
    add(byCamera, camera, f, w);
  }
  const whole = num(score.whole, "the score's whole");
  const share = whole > 0 ? num(score.expected_yield, "the score's expected_yield") : null;
  return {
    overall: { found, whole, share },
    captures: [...byCapture.entries()]
      .sort(([x], [y]) => x - y)
      .map(([capture, [f, w]]) => ({ capture, ...ratio(f, w) })),
    cameras: [...byCamera.entries()]
      .sort(([x], [y]) => (x < y ? -1 : x > y ? 1 : 0))
      .map(([camera, [f, w]]) => ({ camera, ...ratio(f, w) })),
    viewsLost: typeof score.views_lost === "number" ? score.views_lost : 0,
    outsideValidated: strings(a.outside_validated),
    notes: strings(a.notes),
    ms: (typeof a.solve_ms === "number" ? a.solve_ms : 0) + (typeof a.predict_ms === "number" ? a.predict_ms : 0),
  };
}

/** The lowest capture of a prediction (the one to look at first), or null. */
export function weakest(p: Predicted): (Found & { capture: number }) | null {
  let low: (Found & { capture: number }) | null = null;
  for (const c of p.captures) if (c.share !== null && (low === null || c.share < low.share!)) low = c;
  return low;
}

/** What the Simulate panel says the prediction is, on hover. */
export const PREDICTED_ABOUT =
  "calib-light's yield model (refitted on etendue's rendered arms, docs/measurements/cell_yield_refit.md in " +
  "calib-light): each marker wholly in view is found with a probability that falls with its blur relative to its " +
  "size, with clipping, with a veil step across it and with obliquity. Validated on one soft table at the pupils " +
  "without an enclosure, and on a 1 m white box (ρ 0.9) lit by four up-facing strips, 6.9–40 W radiant in all; " +
  "outside that it extrapolates, and the row says where. A prediction from the light field, not a render: the " +
  "rendered figure beside it counts the markers in view, the prediction those wholly in view.";
