/**
 * "Render this pose": one capture at the playhead's joint positions, rendered photometrically
 * with the cell's photometric document (`./documents`) and the studio's overrides, into a scratch
 * dataset kept apart from the designed ones (`<project>/datasets/_preview/<cell>/<slot>`). Here: the
 * one-capture program, the request, and whether the playhead is at the rendered pose. The
 * photometry is the pipeline's (`etendue_cli::render`); this only names it.
 */

import type { ScenarioSpec, SceneSpec } from "@etendue/wasm";

import type { DatasetRequest, DetectorSection, PhotometricRequest } from "../../kernel/native";
import type { PhotometricDoc } from "./documents";

/** The preview capture's id. */
export const PREVIEW_CAPTURE = "preview";
/** The scratch datasets' folder under a project's `datasets/`. */
export const PREVIEW_FOLDER = "_preview";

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

/** The scene with `lights` applied: a power replaced, a light off at none (its housing stays). */
export function litScene(scene: SceneSpec, lights: Overrides["lights"]): SceneSpec {
  if (Object.keys(lights).length === 0) return scene;
  const out = (scene.lights ?? []).map((l) => {
    const power = lights[l.id];
    return power === undefined ? l : { ...l, power_w: power === "off" ? 0 : power };
  });
  return { ...scene, lights: out };
}

/** Everything of a pose's image that a kept render can show changed, as one comparable text. */
export function lightKey(scene: SceneSpec, overrides: Overrides, document: string | null): string {
  const lit = litScene(scene, overrides.lights);
  return JSON.stringify([
    document,
    overrides.exposureS,
    overrides.gainDnPerElectron,
    overrides.laserExposureS,
    overrides.laserGain,
    (lit.lights ?? []).map((l) => [l.id, l.power_w, l.color, l.film ?? null]),
    (lit.cameras ?? []).map((c) => [c.id, c.film ?? null]),
    lit.ambient ?? null,
  ]);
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
/**
 * The supersampling of each quality. A final frame takes the CLI's default, 2, at which the
 * render's noise in the image is close to white (P29 step 1d); a quick look keeps 1, at a
 * quarter of the render pixels.
 */
export const QUALITY_SUPERSAMPLE: Record<Quality, number> = { quick: 1, final: 2 };

/** The photometric document (none: the shell's typical camera) with the values changed in the studio. */
export function photometricOf(
  document: PhotometricDoc | null,
  overrides: Overrides,
  blur: Pick<PhotometricRequest, "blur" | "optics">,
): PhotometricRequest {
  const photometric: PhotometricRequest = { ...(document && { document: document.path }), ...blur };
  if (overrides.exposureS !== null) photometric.exposureS = overrides.exposureS;
  if (overrides.gainDnPerElectron !== null) photometric.gainDnPerElectron = overrides.gainDnPerElectron;
  if (overrides.laserExposureS !== null) photometric.laserExposureS = overrides.laserExposureS;
  if (overrides.laserGain !== null) photometric.laserGain = overrides.laserGain;
  return photometric;
}

/** The request of a preview render. */
export function previewRequest({
  scene,
  origin,
  dt,
  robots,
  joints,
  output,
  document,
  cameras = [],
  detector = null,
  overrides,
  quality,
  reuse,
  blur = {},
}: {
  scene: SceneSpec;
  origin: string | null;
  dt: number;
  robots: readonly string[];
  joints: readonly number[][];
  output: string;
  /** None: the shell's typical camera. */
  document: PhotometricDoc | null;
  /** The cameras to render; every one if empty. */
  cameras?: string[];
  /** The detector's settings; absent, etendue's for the target. */
  detector?: DetectorSection | null;
  overrides: Overrides;
  quality: Quality;
  /** Kept renders this one may be made from. */
  reuse?: DatasetRequest["reuse"];
  /** The blur fold's edits of the document's blur and optics (`blurRequest`). */
  blur?: Pick<PhotometricRequest, "blur" | "optics">;
}): DatasetRequest {
  return {
    scene: litScene(scene, overrides.lights),
    origin,
    scenario: previewScenario(dt, robots, joints),
    output,
    render: true,
    samples: QUALITY_SAMPLES[quality],
    supersample: QUALITY_SUPERSAMPLE[quality],
    sensor: null,
    cameras,
    scratch: true,
    cpu: false,
    blender: null,
    allowBlenderVersion: false,
    photometric: photometricOf(document, overrides, blur),
    ...(detector && { detector }),
    ...(reuse && { reuse }),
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
