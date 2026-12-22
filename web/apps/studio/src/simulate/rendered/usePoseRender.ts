/**
 * What a render of the playhead's pose is asked with: the camera, the photometric document, the
 * values changed in the studio, and the attempt they make. Shared by the Render fold, which starts
 * one with Blender, and by `InstantLight`, which makes one from a kept render.
 */

import { type Playhead, usePlayhead } from "@vitavision/workbench";

import type { Baked } from "../../kernel/etendue";
import { type Attempt, freeSlot } from "../../state/attempts";
import { type DatasetRunner, attemptOf, useDatasetRun } from "../../state/datasetRun";
import { blurKey, blurRequest } from "../blur/store";
import { useBlenderStatus } from "../panel/useBlenderStatus";
import { useWall, wallStore } from "../wallStore";
import { detectorText } from "./detector";
import { useDefaultDetector, useDetectorSection } from "./detectorStore";
import { type DocPlace, resolveDocument, useCellDocs } from "./documents";
import { lightKey, previewRequest, sameJoints } from "./preview";
import { ALL_CAMERAS, usePoseSettings } from "./renderPoseStore";

export interface PoseRenderProps {
  current: Baked;
  playhead: Playhead;
  runner: DatasetRunner;
  /** Where the photometric documents are: the open project's folder, and the cell's in it. */
  project: DocPlace | null;
  /** The folder of the cell's scratch datasets, or null when nothing can be written. */
  output: string | null;
  /** The cell's last edit, by its undo label. */
  lastEdit: string | null;
}

/** `value` for reading: four significant digits. */
const short = (value: number): string => `${Number(value.toPrecision(4))}`;

/** The folders of `attempts`, that of the one shown first, each once. */
function folders(attempts: readonly Attempt[], shown: Attempt | null): string[] {
  const all = attempts.map((a) => a.dataset.output).reverse();
  return [...new Set(shown ? [shown.dataset.output, ...all] : all)];
}

export function usePoseRender({ current, playhead, runner, project, output, lastEdit }: PoseRenderProps) {
  const { scene, origin, scenario, label } = current.loaded;
  const cameras = (scene.cameras ?? []).map((c) => c.id);
  const lights = scene.lights ?? [];
  const k = usePlayhead(playhead);
  const joints = current.baked.samples[k]?.joint_positions ?? [];
  const state = useDatasetRun(runner);
  const cell = origin ?? `label:${label}`;
  const attempts = state.attempts.filter((a) => a.cell === cell);
  const preview = attemptOf({ attempts }, state.shown);
  const [settings, setSettings] = usePoseSettings(cell);
  const { chosen, overrides, quality, camera: asked } = settings;
  const { focus } = useWall();
  const camera =
    asked === ALL_CAMERAS
      ? null
      : ([asked, focus].find((c) => c !== null && cameras.includes(c)) ?? cameras[0] ?? null);
  const target = useDefaultDetector(scene);
  const [section] = useDetectorSection(cell);
  const blender = useBlenderStatus(origin);
  const found = useCellDocs(project);
  const choice = found ? resolveDocument(found, cameras, chosen) : null;
  const doc = choice?.doc ?? null;
  const blocked =
    output === null
      ? "There is no folder to render into: open a project for writing."
      : cameras.length === 0
        ? "The scene has no camera."
        : blender !== null && !blender.found
          ? `Blender was not found${blender.message ? `: ${blender.message}` : ""}.`
          : null;
  const shownAt = preview ? current.baked.samples.findIndex((s) => sameJoints(s.joint_positions, preview.joints)) : -1;
  const light = lightKey(scene, overrides, doc?.path ?? null);

  /** Make an attempt: with Blender, or (`only`) from a kept render, or not at all. */
  const make = (only: boolean) => {
    if (output === null) return;
    const slot = freeSlot(attempts, cell);
    const folder = `${output}/${slot}`;
    const detector = section ?? target?.settings ?? null;
    const power = (l: (typeof lights)[number]) => {
      const over = overrides.lights[l.id];
      return over === "off" ? "off" : `${short(over ?? l.power_w)} W`;
    };
    const exposure = overrides.exposureS ?? doc?.exposureS ?? null;
    const gain = overrides.gainDnPerElectron ?? doc?.gainDnPerElectron ?? null;
    const laserExposure = overrides.laserExposureS ?? doc?.laserFrame?.exposureS ?? null;
    const laserGain = overrides.laserGain ?? doc?.laserFrame?.gain ?? null;
    const lasers = (scene.lasers ?? []).length > 0;
    // Seen alone, the camera rendered fills the wall.
    if (!only) wallStore.set({ focus: camera, preferRendered: true });
    runner.renderPose({
      cell,
      slot,
      light,
      joints: joints.map((q) => [...q]),
      settings: {
        camera: camera ?? "all",
        quality,
        exposure: exposure === null ? "automatic" : `${short(exposure * 1e3)} ms`,
        ...(gain !== null && { gain: `${short(gain)} DN/e⁻` }),
        ...(lasers && laserExposure !== null && { "laser exposure": `${short(laserExposure * 1e6)} µs` }),
        ...(lasers && laserGain !== null && { "laser gain": `×${short(laserGain)}` }),
        ...Object.fromEntries(lights.map((l) => [l.id, power(l)])),
        ...Object.fromEntries(
          [...lights, ...(scene.cameras ?? [])].flatMap((e) =>
            e.film ? [[`${e.id} polariser`, `${short((e.film.axis_rad * 180) / Math.PI)}°`]] : [],
          ),
        ),
        ...(scene.ambient && { ambient: `${short(scene.ambient.radiance)} W/(m²·sr)` }),
        ...(lastEdit !== null && { "last edit": lastEdit }),
        ...(target && detector && { detector: detectorText(target, detector) }),
      },
      request: previewRequest({
        scene,
        origin,
        dt: scenario?.dt ?? 0.01,
        robots: current.baked.robots.map((r) => r.id),
        joints,
        output: folder,
        document: doc,
        cameras: camera === null ? [] : [camera],
        detector,
        overrides,
        quality,
        reuse: { from: folders(attempts, preview).filter((f) => f !== folder), only },
        ...(doc && { blur: blurRequest(blurKey(cell, doc.name)) }),
      }),
    });
  };

  return {
    cameras,
    lights,
    camera,
    choice,
    doc,
    found,
    blocked,
    k,
    shownAt,
    preview,
    attempts,
    state,
    settings,
    setSettings,
    light,
    /** Whether everything a render is asked with is known. */
    ready: blocked === null && target !== undefined && (project === null || found !== null),
    make,
  };
}
