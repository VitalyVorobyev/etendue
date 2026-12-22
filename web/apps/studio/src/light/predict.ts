/**
 * What the shell's light prediction answers (`etendue_light`): the share of a ring grid's markers
 * the open cell's light lets the detector find, and the lights a search suggests.
 */

import type { LightSpec, ScenarioSpec, SceneSpec } from "@etendue/wasm";
import { Channel, invoke } from "@tauri-apps/api/core";

import type { PhotometricRequest } from "../kernel/native";
import { mm, percent, px, withUnit } from "../units";

/** The open cell as edited. */
export interface CellRequest {
  scene: SceneSpec;
  origin: string | null;
  scenario: ScenarioSpec;
  photometric: PhotometricRequest;
}

/** Markers wholly in view of one capture or camera, and how many of them are expected to be found. */
export interface Share {
  id: string;
  whole: number;
  found: number;
}

/** One camera at one capture: markers, and median levels (DN) around one. */
export interface ViewShare {
  capture: number;
  camera: number;
  whole: number;
  found: number;
  white_dn: number;
  black_dn: number;
  veil_dn: number;
  blur_px: number;
}

/** Irradiance over the print at one capture, W/m²: row by row from its top, as one looks at it. */
export interface LightMap {
  size: [number, number];
  extent_m: [number, number];
  irradiance: number[];
}

export interface Score {
  whole: number;
  found: number;
  share: number;
  views: number;
  views_lost: number;
  noise_px: number;
  white_dn: number;
  black_dn: number;
  veil_dn: number;
  contrast: number;
  blur_px: number;
  saturated: number;
  mirrored_views: number;
  veil_step_views: number;
  veil_step_share: number;
  radiant_power_w: number;
  captures: Share[];
  cameras: Share[];
  by_view: ViewShare[];
  /** By capture; empty in a suggestion's score. */
  light_maps: LightMap[];
  outside_validated: string[];
  notes: string[];
}

export interface Suggestion {
  lights: LightSpec[];
  score: Score;
  share_range: [number, number];
  better: boolean;
}

export interface Suggestions {
  present: Score;
  suggestions: Suggestion[];
  tried: number;
}

export interface SearchOptions {
  max_lights: number;
  max_power_w: number | null;
  clear_radius_m: number;
}

export interface SearchProgress {
  tried: number;
  planned: number;
}

export const scoreLight = (request: CellRequest): Promise<Score> => invoke<Score>("light_score", { request });

export function suggestLight(
  runId: string,
  request: CellRequest,
  options: SearchOptions,
  onProgress: (p: SearchProgress) => void,
): Promise<Suggestions> {
  const channel = new Channel<SearchProgress>();
  channel.onmessage = onProgress;
  return invoke<Suggestions>("light_suggest", { runId, request, options, onProgress: channel });
}

/** Whether `a` and `b` ask the same, but for the lights if `butLights`. */
export function sameRequest(a: CellRequest | null, b: CellRequest | null, butLights = false): boolean {
  if (a === null || b === null) return a === b;
  const key = (r: CellRequest) => JSON.stringify([butLights ? { ...r.scene, lights: [] } : r.scene, r.photometric]);
  return a.origin === b.origin && a.scenario === b.scenario && key(a) === key(b);
}

/** The capture whose markers are expected to be found least, of those that see any. */
export function weakest(captures: readonly Share[]): (Share & { index: number }) | null {
  let low: (Share & { index: number }) | null = null;
  captures.forEach((c, index) => {
    if (c.whole > 0 && (low === null || c.found / c.whole < low.found / low.whole)) low = { ...c, index };
  });
  return low;
}

/** What most limits the detection, in a sentence; null when nearly every marker is expected. */
export function limit(s: Score): string | null {
  if (s.whole === 0) return "No marker is wholly in view at any capture.";
  if (s.saturated > 0.01) return `${percent(s.saturated, 0)} of the markers are overexposed.`;
  if (s.veil_step_views > 0) {
    return `In ${s.veil_step_views} of ${s.views} views a light is mirrored in the target with an edge across a marker.`;
  }
  if (s.share > 0.95) return null;
  if (s.contrast < 0.2) return "The markers have little contrast: too little light, or too much of it mirrored.";
  return `Not the light: the image is blurred by ${px(s.blur_px, 1)}, or the target is seen too obliquely.`;
}

/** A light in a few words: its kind, size and power. */
export function describe(l: LightSpec): string {
  const power = withUnit(l.power_w, 1, "W");
  switch (l.shape.type) {
    case "annulus":
      return `Ring table, ${mm(l.shape.inner_radius_m, 0)} to ${mm(l.shape.outer_radius_m, 0)} radius, ${power}`;
    case "area":
      return `Panel, ${(l.shape.size_m[0] * 1e3).toFixed(0)} × ${mm(l.shape.size_m[1], 0)}, ${power}`;
    default:
      return `${l.id}, ${power}`;
  }
}
