/**
 * "Render this pose": one capture at the playhead's joint positions, rendered photometrically
 * with the cell's photometric document and the studio's overrides, into a scratch dataset kept
 * apart from the designed ones (`<project>/datasets/_preview/<cell>`). Here: the documents a
 * project offers, the one-capture program, the request, and whether the playhead is at the
 * rendered pose. The photometry is the pipeline's (`etendue_cli::render`); this only names it.
 */

import type { ScenarioSpec, SceneSpec } from "@etendue/wasm";

import type { FileSource } from "../../io/source";
import type { DatasetRequest, PhotometricRequest } from "../../kernel/native";

/** The preview capture's id. */
export const PREVIEW_CAPTURE = "preview";
/** The scratch datasets' folder under a project's `datasets/`. */
export const PREVIEW_FOLDER = "_preview";

/** What the studio shows of a photometric document, as it reads (the values are the document's). */
export interface PhotometricDoc {
  /** The file name, in the project's folder, and its absolute path. */
  name: string;
  path: string;
  /** A fixed exposure, seconds; null for an automatic one. */
  exposureS: number | null;
  /** The conversion gain, DN per electron (null: the full well reaches the top code). */
  gainDnPerElectron: number | null;
  bits: number | null;
  /** The laser frame's own exposure and gain, if the document gives one. */
  laserFrame: { exposureS: number; gain: number } | null;
  /** The cameras the document names (its blur and optics). */
  cameras: string[];
}

interface RawDoc {
  exposure?: { type?: string; exposure_s?: number };
  gain_dn_per_electron?: number;
  bits?: number;
  laser_frame?: { exposure_s?: number; gain?: number };
  blur?: Record<string, unknown>;
  optics?: Record<string, unknown>;
}

/** `text` as a photometric document's studio view, or null when it is not one. */
export function photometricDoc(name: string, path: string, text: string): PhotometricDoc | null {
  let raw: RawDoc;
  try {
    raw = JSON.parse(text) as RawDoc;
  } catch {
    return null;
  }
  if (typeof raw !== "object" || raw === null || typeof raw.exposure !== "object") return null;
  const lf = raw.laser_frame;
  return {
    name,
    path,
    exposureS:
      raw.exposure.type === "fixed" && typeof raw.exposure.exposure_s === "number" ? raw.exposure.exposure_s : null,
    gainDnPerElectron: typeof raw.gain_dn_per_electron === "number" ? raw.gain_dn_per_electron : null,
    bits: typeof raw.bits === "number" ? raw.bits : null,
    laserFrame: lf && typeof lf.exposure_s === "number" ? { exposureS: lf.exposure_s, gain: lf.gain ?? 1 } : null,
    cameras: [...new Set([...Object.keys(raw.blur ?? {}), ...Object.keys(raw.optics ?? {})])].sort(),
  };
}

/** The photometric documents (`photometric*.json`) in `folder` of `source`, by name. */
export async function photometricDocs(source: FileSource, folder: string): Promise<PhotometricDoc[]> {
  const names = ((await source.list?.(folder)) ?? []).filter((n) => /^photometric.*\.json$/.test(n)).sort();
  const docs = await Promise.all(
    names.map(async (name) => {
      const path = folder === "" ? name : `${folder.replace(/\/+$/, "")}/${name}`;
      const text = await source.readText(path).catch(() => null);
      return text === null ? null : photometricDoc(name, source.absolute?.(path) ?? path, text);
    }),
  );
  return docs.filter((d): d is PhotometricDoc => d !== null);
}

/**
 * The document for a cell of `cameras`: the one naming exactly these cameras, else one naming
 * them all, else one naming none (`photometric.json`, say); null when none fits.
 */
export function documentFor(docs: readonly PhotometricDoc[], cameras: readonly string[]): PhotometricDoc | null {
  const all = (d: PhotometricDoc) => cameras.every((c) => d.cameras.includes(c));
  return (
    docs.find((d) => all(d) && d.cameras.length === cameras.length) ??
    docs.find(all) ??
    docs.find((d) => d.cameras.length === 0) ??
    null
  );
}

/** The studio's settings over a document; a null value is the document's. */
export interface Overrides {
  exposureS: number | null;
  gainDnPerElectron: number | null;
  laserExposureS: number | null;
  laserGain: number | null;
  /** By light id: its power, watts, or `off`. A light not named is as the scene has it. */
  lights: Record<string, number | "off">;
}

export const NO_OVERRIDES: Overrides = {
  exposureS: null,
  gainDnPerElectron: null,
  laserExposureS: null,
  laserGain: null,
  lights: {},
};

/** The scene with `lights` applied: a light off is left out, a power replaced. */
export function litScene(scene: SceneSpec, lights: Overrides["lights"]): SceneSpec {
  if (Object.keys(lights).length === 0) return scene;
  const out = (scene.lights ?? [])
    .filter((l) => lights[l.id] !== "off")
    .map((l) => {
      const power = lights[l.id];
      return typeof power === "number" ? { ...l, power_w: power } : l;
    });
  return { ...scene, lights: out };
}

/** The program of one capture at `joints` (per robot, in the bake's robot order). */
export function previewScenario(dt: number, robots: readonly string[], joints: readonly number[][]): ScenarioSpec {
  return {
    version: 1,
    dt,
    description: "Render this pose: the studio's playhead, one capture",
    steps: [
      ...robots.map((robot, i) => ({ type: "ptp_joints" as const, robot, q: [...joints[i]!], speed_scale: 1 })),
      { type: "capture" as const, id: PREVIEW_CAPTURE },
    ],
  };
}

/** Render quality: a quick look, or the samples of a final frame. */
export type Quality = "quick" | "final";
export const QUALITY_SAMPLES: Record<Quality, number> = { quick: 32, final: 256 };

/** The request of a preview render. */
export function previewRequest({
  scene,
  origin,
  dt,
  robots,
  joints,
  output,
  document,
  overrides,
  quality,
}: {
  scene: SceneSpec;
  origin: string | null;
  dt: number;
  robots: readonly string[];
  joints: readonly number[][];
  output: string;
  document: PhotometricDoc;
  overrides: Overrides;
  quality: Quality;
}): DatasetRequest {
  const photometric: PhotometricRequest = { document: document.path };
  if (overrides.exposureS !== null) photometric.exposureS = overrides.exposureS;
  if (overrides.gainDnPerElectron !== null) photometric.gainDnPerElectron = overrides.gainDnPerElectron;
  if (overrides.laserExposureS !== null) photometric.laserExposureS = overrides.laserExposureS;
  if (overrides.laserGain !== null) photometric.laserGain = overrides.laserGain;
  return {
    scene: litScene(scene, overrides.lights),
    origin,
    scenario: previewScenario(dt, robots, joints),
    output,
    render: true,
    samples: QUALITY_SAMPLES[quality],
    supersample: 1,
    sensor: null,
    cameras: [],
    cpu: false,
    blender: null,
    allowBlenderVersion: false,
    photometric,
  };
}

/** Joint tolerance of the playhead being at a preview's pose, radians (or metres). */
const SAME_Q = 1e-9;

/** Whether `a` and `b` (per robot) are the same joint positions. */
export function sameJoints(a: readonly (readonly number[])[], b: readonly (readonly number[])[]): boolean {
  return (
    a.length === b.length &&
    a.every((q, i) => q.length === b[i]!.length && q.every((v, j) => Math.abs(v - b[i]![j]!) <= SAME_Q))
  );
}
