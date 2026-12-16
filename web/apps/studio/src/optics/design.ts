/**
 * A laser-triangulation head as the Optics workspace edits it: the parts (sensor, lens, laser),
 * the camera's setting (f-number, focus, tilt), where the laser sits (a baseline off the camera
 * axis, aimed at a point on it), the window it must work in and how its stripe is exposed. `toDesign` turns it into the
 * library's `HeadDesign`, with the camera's params derived by the kernel (ADR 0008).
 */

import {
  type CameraSpec,
  type HeadDesign,
  type LaserPart,
  type LaserSpec,
  type LensPart,
  type LibraryItem,
  deriveOptics,
} from "@etendue/wasm";
import { Matrix4, Quaternion, Vector3 } from "three";

import { LIBRARY_VERSION, type Project, itemsOf } from "../io/project";
import { STRIPE_DEFAULTS, type SensorNoise, noiseFor, noiseOf } from "./stripe";

export interface HeadParams {
  /** The design's name and library id. */
  name: string;
  id: string;
  /** The sensor; `noise` is its library part's radiometric data, when known. */
  sensor: { name: string; pixel_pitch_m: number; resolution: [number, number]; noise: SensorNoise | null };
  lens: {
    name: string;
    focal_length_m: number;
    min_f_number: number;
    principal_gap_m: number;
    entrance_pupil_m: number;
  };
  f_number: number;
  /** From the camera's image-plane datum (m). */
  focus_distance_m: number;
  /** Physical sensor tilt `[τx, τy]` (rad). */
  tilt: [number, number];
  /** The laser part; the waist is `waist_distance_m` from the laser along each ray (0: at it). */
  laser: {
    name: string;
    wavelength_nm: number;
    fan_half_angle: number;
    beam_waist_m: number | null;
    waist_distance_m: number;
    /** Optical power (mW), when known. */
    power_mw: number | null;
  };
  fan_length_m: number;
  /** The laser's origin: `baseline` off the camera axis (toward camera −y), `height` along it (m). */
  baseline_m: number;
  height_m: number;
  /** Where the laser's central ray crosses the camera axis (m from the datum). */
  aim_m: number;
  /** The window, centred on the aim point: depth along the laser, width along its line (m). */
  depth_m: number;
  width_m: number;
  /** The blur the window must stay under (px). */
  max_blur_px: number;
  /** The stripe's exposure (s), the surface's Lambertian reflectance, and the SNR its dimmest point must reach. */
  exposure_s: number;
  reflectance: number;
  target_snr: number;
}

/** The laser's pose in the camera body for `p`: its line along camera x, aimed at the axis. */
export function laserPose(p: HeadParams): {
  rotation: [number, number, number, number];
  translation: [number, number, number];
} {
  const origin = new Vector3(0, -p.baseline_m, p.height_m);
  const central = new Vector3(0, 0, p.aim_m).sub(origin).normalize();
  const line = new Vector3(1, 0, 0);
  const normal = new Vector3().crossVectors(line, central);
  const q = new Quaternion().setFromRotationMatrix(new Matrix4().makeBasis(normal, line, central));
  return { rotation: [q.x, q.y, q.z, q.w], translation: [origin.x, origin.y, origin.z] };
}

/** The distance from the laser's origin to its aim point (m): the window's centre. */
export function aimDistance(p: Pick<HeadParams, "baseline_m" | "height_m" | "aim_m">): number {
  return Math.hypot(p.baseline_m, p.aim_m - p.height_m);
}

/** The window's range along the laser's central ray, from its origin (m). */
export function windowRange(p: HeadParams): [number, number] {
  const centre = aimDistance(p);
  return [Math.max(1e-3, centre - p.depth_m / 2), centre + p.depth_m / 2];
}

/** The library's design for `p`. Throws when the optics are not physical (a focus too close). */
export function toDesign(p: HeadParams): HeadDesign {
  const [w, h] = p.sensor.resolution;
  const optics = {
    sensor: { name: p.sensor.name, pixel_pitch_m: p.sensor.pixel_pitch_m },
    lens: {
      name: p.lens.name,
      focal_length_m: p.lens.focal_length_m,
      f_number: p.f_number,
      principal_gap_m: p.lens.principal_gap_m,
      entrance_pupil_m: p.lens.entrance_pupil_m,
    },
    focus_distance_m: p.focus_distance_m,
    tilt_rad: p.tilt,
  };
  const asBuilt = {
    projection: { type: "pinhole" as const },
    distortion: { type: "none" as const },
    sensor: { type: "identity" as const },
    intrinsics: { fx: 1, fy: 1, cx: w / 2, cy: h / 2 },
  };
  const { params } = deriveOptics(optics, asBuilt);
  const [near, far] = windowRange(p);
  return {
    camera: { params, resolution: [w, h], optics },
    laser: {
      wavelength_nm: p.laser.wavelength_nm,
      fan_half_angle: p.laser.fan_half_angle,
      ...(p.laser.beam_waist_m !== null ? { beam_waist_m: p.laser.beam_waist_m } : {}),
      ...(p.laser.waist_distance_m > 0 ? { waist_distance_m: p.laser.waist_distance_m } : {}),
      ...(p.laser.power_mw !== null ? { power_mw: p.laser.power_mw } : {}),
    },
    fan_length_m: p.fan_length_m,
    camera_se3_laser: laserPose(p),
    window: { near_m: near, far_m: far, width_m: p.width_m, max_blur_px: p.max_blur_px },
  };
}

/** `p` with the camera setting `s` (an optimiser's, say). */
export function withSetting(
  p: HeadParams,
  s: { tilt: [number, number]; focus_distance_m: number; f_number: number },
): HeadParams {
  return { ...p, tilt: s.tilt, focus_distance_m: s.focus_distance_m, f_number: s.f_number };
}

/** `p` with the library lens `lens` (named `name`), its f-number kept within the lens's. */
export function withLens(p: HeadParams, name: string, lens: LensPart): HeadParams {
  return {
    ...p,
    lens: {
      name,
      focal_length_m: lens.focal_length_m,
      min_f_number: lens.min_f_number,
      principal_gap_m: lens.principal_gap_m ?? 0,
      entrance_pupil_m: lens.entrance_pupil_m ?? 0,
    },
    f_number: Math.max(p.f_number, lens.min_f_number),
  };
}

/** Where a new head's laser sits. */
const PLACE = { baseline_m: 0.1, height_m: 0.05, aim_m: 0.35 };

/**
 * The laser of a library part, for a head placed as `place`. A part that does not say where it is
 * focused is focused at the aim point: a line laser focuses where it is used, and a waist at the
 * laser itself would make a thin beam a thick stripe.
 */
export function laserParams(
  part: {
    name: string;
    laser: Pick<LaserPart, "wavelength_nm" | "fan_half_angle" | "beam_waist_m" | "waist_distance_m" | "power_mw">;
  },
  place: Pick<HeadParams, "baseline_m" | "height_m" | "aim_m">,
): HeadParams["laser"] {
  return {
    name: part.name,
    wavelength_nm: part.laser.wavelength_nm,
    fan_half_angle: part.laser.fan_half_angle,
    beam_waist_m: part.laser.beam_waist_m ?? null,
    waist_distance_m: part.laser.waist_distance_m ?? aimDistance(place),
    power_mw: part.laser.power_mw ?? null,
  };
}

/**
 * A head to start from: the project's default camera when it is physical (its sensor, lens and
 * setting), else its first sensor and a 25 mm lens; its default laser, else its first.
 */
export function initialHead(project: Project | null): HeadParams {
  const fallback = startingParts(project);
  const ref = project?.manifest.defaults?.camera;
  const camera = ref ? project?.library.get(ref)?.camera : undefined;
  const optics = camera?.optics;
  if (!camera || !optics) return fallback;
  return {
    ...fallback,
    sensor: sensorOf(project, optics.sensor, camera.resolution),
    lens: {
      name: optics.lens.name ?? "lens",
      focal_length_m: optics.lens.focal_length_m,
      min_f_number: Math.min(1.4, optics.lens.f_number),
      principal_gap_m: optics.lens.principal_gap_m ?? 0,
      entrance_pupil_m: optics.lens.entrance_pupil_m ?? 0,
    },
    f_number: optics.lens.f_number,
  };
}

/** A camera's sensor as its optics name it, with the project's noise data for it. */
export function sensorOf(
  project: Project | null,
  sensor: { name?: string | null; pixel_pitch_m: number },
  resolution: [number, number],
): HeadParams["sensor"] {
  const s = { name: sensor.name ?? "sensor", pixel_pitch_m: sensor.pixel_pitch_m, resolution };
  return { ...s, noise: noiseFor(project, s) };
}

function startingParts(project: Project | null): HeadParams {
  const first = (kind: "sensor" | "lens" | "laser") => (project ? itemsOf(project, kind)[0]?.[1] : undefined);
  const sensor = first("sensor");
  const lens =
    itemsOf(project ?? EMPTY, "lens").find(([, l]) => l.lens!.focal_length_m === 0.025)?.[1] ?? first("lens");
  const defaultLaser = project?.manifest.defaults?.laser;
  const laser = (defaultLaser ? project?.library.get(defaultLaser) : undefined) ?? first("laser");
  return {
    name: "Laser head",
    id: "laser_head",
    sensor: sensor?.sensor
      ? {
          name: sensor.name,
          pixel_pitch_m: sensor.sensor.pixel_pitch_m,
          resolution: sensor.sensor.resolution,
          noise: noiseOf(sensor.sensor),
        }
      : {
          name: "Sony IMX174",
          pixel_pitch_m: 5.86e-6,
          resolution: [1936, 1216],
          noise: { peak_qe: 0.78, well_depth_e: 32000, read_noise_e: 6 },
        },
    lens: lens?.lens
      ? {
          name: lens.name,
          focal_length_m: lens.lens.focal_length_m,
          min_f_number: lens.lens.min_f_number,
          principal_gap_m: lens.lens.principal_gap_m ?? 0,
          entrance_pupil_m: lens.lens.entrance_pupil_m ?? 0,
        }
      : { name: "25 mm", focal_length_m: 0.025, min_f_number: 1.4, principal_gap_m: 0, entrance_pupil_m: 0 },
    f_number: 4,
    focus_distance_m: 0.35,
    tilt: [0, 0],
    laser: laserParams(
      laser?.laser
        ? { name: laser.name, laser: laser.laser }
        : {
            name: "660 nm line laser",
            laser: { wavelength_nm: 660, fan_half_angle: 0.26, beam_waist_m: 5e-5, power_mw: 30 },
          },
      PLACE,
    ),
    fan_length_m: 1,
    ...PLACE,
    depth_m: 0.12,
    width_m: 0.04,
    max_blur_px: 2,
    ...STRIPE_DEFAULTS,
  };
}

const EMPTY: Project = {
  source: { name: "", has: () => false, readText: () => Promise.reject(new Error("empty")), url: () => "" },
  root: "",
  location: "",
  write: null,
  manifest: { version: 1, name: "" },
  cells: [],
  library: new Map(),
  own: new Map(),
  layers: new Map(),
  problems: [],
};

/** The library item for `p`, to save. */
export function toItem(p: HeadParams): LibraryItem {
  return { version: LIBRARY_VERSION, id: p.id, name: p.name, head: toDesign(p) };
}

/**
 * `p` from a library head, when its laser sits as this editor places lasers (its line along
 * camera x, aimed at the axis); `null` otherwise. The sensor's noise data comes from `project`'s
 * sensor of that name.
 */
export function fromItem(item: LibraryItem, project: Project | null = null): HeadParams | null {
  const head = item.head;
  const optics = head?.camera.optics;
  if (!head || !optics) return null;
  const [ox, oy, oz] = head.camera_se3_laser.translation;
  const q = new Quaternion(...head.camera_se3_laser.rotation);
  const line = new Vector3(0, 1, 0).applyQuaternion(q);
  const central = new Vector3(0, 0, 1).applyQuaternion(q);
  if (Math.abs(ox) > 1e-9 || Math.abs(Math.abs(line.x) - 1) > 1e-9 || Math.abs(central.y) < 1e-9) return null;
  const t = -oy / central.y;
  const aim = oz + t * central.z;
  const window = head.window;
  const centre = Math.hypot(oy, aim - oz);
  return {
    name: item.name,
    id: item.id,
    sensor: sensorOf(project, optics.sensor, head.camera.resolution),
    lens: {
      name: optics.lens.name ?? "lens",
      focal_length_m: optics.lens.focal_length_m,
      min_f_number: Math.min(1.4, optics.lens.f_number),
      principal_gap_m: optics.lens.principal_gap_m ?? 0,
      entrance_pupil_m: optics.lens.entrance_pupil_m ?? 0,
    },
    f_number: optics.lens.f_number,
    focus_distance_m: optics.focus_distance_m,
    tilt: optics.tilt_rad ?? [0, 0],
    laser: {
      name: "laser",
      wavelength_nm: head.laser.wavelength_nm,
      fan_half_angle: head.laser.fan_half_angle,
      beam_waist_m: head.laser.beam_waist_m ?? null,
      waist_distance_m: head.laser.waist_distance_m ?? 0,
      power_mw: head.laser.power_mw ?? null,
    },
    fan_length_m: head.fan_length_m,
    baseline_m: -oy,
    height_m: oz,
    aim_m: aim,
    depth_m: window ? window.far_m - window.near_m : 0.1,
    width_m: window?.width_m ?? 0.04,
    max_blur_px: window?.max_blur_px ?? 2,
    ...STRIPE_DEFAULTS,
    // A window off its centre is re-centred on the aim point.
    ...(window ? { depth_m: 2 * Math.max(centre - window.near_m, window.far_m - centre) } : {}),
  };
}

/**
 * The camera and laser of `p` for a scene: the camera (with its optics) at `cameraPose` in
 * `parent`, the laser on the camera's body, linked to it. Ids are `cameraId` and `laserId`.
 */
export function placement(
  p: HeadParams,
  parent: string,
  cameraPose: { rotation: [number, number, number, number]; translation: [number, number, number] },
  cameraId: string,
  laserId: string,
): { camera: CameraSpec; laser: LaserSpec } {
  const design = toDesign(p);
  return {
    camera: {
      id: cameraId,
      parent,
      parent_se3_self: cameraPose,
      params: design.camera.params,
      resolution: design.camera.resolution,
      ...(design.camera.optics ? { optics: design.camera.optics } : {}),
    },
    laser: {
      id: laserId,
      parent: cameraId,
      parent_se3_self: design.camera_se3_laser,
      fan_half_angle: p.laser.fan_half_angle,
      fan_length: p.fan_length_m,
      wavelength_nm: p.laser.wavelength_nm,
      // The scene's beam model needs a waist; a laser part without one gets 0.5 mm.
      beam_waist_m: p.laser.beam_waist_m ?? 5e-4,
      ...(p.laser.waist_distance_m > 0 ? { waist_distance_m: p.laser.waist_distance_m } : {}),
      camera: cameraId,
    },
  };
}
