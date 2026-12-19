/**
 * The blur of a cell's cameras as the studio edits it: the photometric document's `blur` and
 * `optics` maps and its wavelength, as pure functions (pattern: `scene/enclosureEdit.ts`).
 *
 * A camera is blurred when the document's `blur` names it. Its blur optics are, in order, the
 * entry's own `optics` (an override for the blur only), the scene camera's optics, and the
 * document's top-level `optics.<camera>` (for a camera whose scene states none; the schema forbids
 * naming a camera that does). So an edit goes to the override where the scene states the optics,
 * and to the top-level entry where it does not.
 */

import type { CameraSpec, OpticsSpec } from "@etendue/wasm";

import type { BlurEntry, PhotometricDoc } from "../rendered/documents";

/** The wavelength a document lights at unless it says (green, nm). */
export const DEFAULT_WAVELENGTH_NM = 550;

/** The blur part of a photometric document. */
export interface BlurDoc {
  wavelength_nm: number;
  blur: Record<string, BlurEntry>;
  optics: Record<string, OpticsSpec>;
}

/** What the studio holds of a document it has none of. */
export const NO_BLUR_DOC: BlurDoc = { wavelength_nm: DEFAULT_WAVELENGTH_NM, blur: {}, optics: {} };

/** `doc`'s blur part (the empty one for no document). */
export function blurDocOf(doc: PhotometricDoc | null): BlurDoc {
  return doc === null
    ? NO_BLUR_DOC
    : { wavelength_nm: doc.wavelengthNm ?? DEFAULT_WAVELENGTH_NM, blur: doc.blur, optics: doc.optics };
}

/** The optics `camera` states in its scene, if it does. */
export const sceneOptics = (camera: CameraSpec): OpticsSpec | null => camera.optics ?? null;

/** The optics the blur of `camera` has: the override, else the scene's, else the document's. */
export function effectiveOptics(doc: BlurDoc, camera: CameraSpec): OpticsSpec | null {
  return doc.blur[camera.id]?.optics ?? sceneOptics(camera) ?? doc.optics[camera.id] ?? null;
}

/** Whether the document blurs `camera`. */
export const isBlurred = (doc: BlurDoc, camera: string): boolean => camera in doc.blur;

/** Whether the blur's optics are an override of the camera's own. */
export const isOverridden = (doc: BlurDoc, camera: string): boolean => doc.blur[camera]?.optics != null;

/** Default pixel pitch of a seeded optics (an IMX174's, the examples' sensor), metres. */
const SEED_PITCH_M = 5.86e-6;

/**
 * Optics for a camera that states none: its pinhole's focal length at a pitch of 5.86 µm, its
 * calibrated tilt, f/2.8 and `focusM` (0.3 m) of focus. A starting point to edit, not a measurement.
 */
export function seedOptics(camera: CameraSpec, focusM = 0.3): OpticsSpec {
  const fx = camera.params.intrinsics.fx;
  const sensor = camera.params.sensor;
  const tilt: [number, number] = sensor.type === "scheimpflug" ? [sensor.tilt_x, sensor.tilt_y] : [0, 0];
  return {
    focus_distance_m: focusM,
    lens: { f_number: 2.8, focal_length_m: fx * SEED_PITCH_M },
    sensor: { pixel_pitch_m: SEED_PITCH_M },
    tilt_rad: tilt,
  };
}

/** `doc` with camera `id`'s blur entry replaced (`null` removes it: sharp). */
function withEntry(doc: BlurDoc, id: string, entry: BlurEntry | null): BlurDoc {
  const { [id]: _old, ...rest } = doc.blur;
  return { ...doc, blur: entry === null ? rest : { ...rest, [id]: entry } };
}

/**
 * Blur on or off for `camera`. On adds an empty entry (the camera's own optics, no floor) and,
 * where no optics are stated anywhere, the document's `optics` entry seeded from the camera (focused
 * at `focusM`, say on the target).
 */
export function setBlur(doc: BlurDoc, camera: CameraSpec, on: boolean, focusM?: number): BlurDoc {
  if (!on) return withEntry(doc, camera.id, null);
  const next = withEntry(doc, camera.id, doc.blur[camera.id] ?? {});
  return effectiveOptics(next, camera) === null ? setStatedOptics(next, camera.id, seedOptics(camera, focusM)) : next;
}

/** The blur floor of `camera` (σ px, clamped at 0); a camera not blurred is left as it is. */
export function setFloor(doc: BlurDoc, id: string, sigmaPx: number): BlurDoc {
  const entry = doc.blur[id];
  if (!entry) return doc;
  const { floor_sigma_px: _old, ...rest } = entry;
  const v = Math.max(0, sigmaPx);
  return withEntry(doc, id, v === 0 ? rest : { ...rest, floor_sigma_px: v });
}

/** The document's top-level optics of `id` replaced (`null` removes them). */
function setStatedOptics(doc: BlurDoc, id: string, optics: OpticsSpec | null): BlurDoc {
  const { [id]: _old, ...rest } = doc.optics;
  return { ...doc, optics: optics === null ? rest : { ...rest, [id]: optics } };
}

/** The blur's optics of `camera` set: an override where the scene states them, else the document's. */
export function setOptics(doc: BlurDoc, camera: CameraSpec, optics: OpticsSpec): BlurDoc {
  if (sceneOptics(camera) === null) return setStatedOptics(doc, camera.id, optics);
  const entry = doc.blur[camera.id];
  return entry ? withEntry(doc, camera.id, { ...entry, optics }) : doc;
}

/** Back to the camera's own optics: the override removed (a camera without any loses its stated ones). */
export function resetOptics(doc: BlurDoc, camera: CameraSpec): BlurDoc {
  if (sceneOptics(camera) === null) return setStatedOptics(doc, camera.id, null);
  const entry = doc.blur[camera.id];
  if (!entry) return doc;
  const { optics: _old, ...rest } = entry;
  return withEntry(doc, camera.id, rest);
}

/** One number of the optics a user edits, in display units. */
export interface OpticsField {
  key: "focus" | "f_number" | "pupil" | "tilt_x" | "tilt_y" | "focal" | "pitch";
  label: string;
  unit: string;
  min: number;
  /** Display units per SI unit (per radian for a tilt). */
  scale: number;
  /** Only where the scene does not state the camera's optics (its focal length and pitch are its own). */
  statedOnly?: boolean;
  get: (o: OpticsSpec) => number;
  set: (o: OpticsSpec, si: number) => OpticsSpec;
}

const tiltOf = (o: OpticsSpec): [number, number] => o.tilt_rad ?? [0, 0];

export const OPTICS_FIELDS: readonly OpticsField[] = [
  {
    key: "focus",
    label: "focus distance",
    unit: "m",
    min: 0.001,
    scale: 1,
    get: (o) => o.focus_distance_m,
    set: (o, v) => ({ ...o, focus_distance_m: v }),
  },
  {
    key: "f_number",
    label: "f-number",
    unit: "f/",
    min: 0.5,
    scale: 1,
    get: (o) => o.lens.f_number,
    set: (o, v) => ({ ...o, lens: { ...o.lens, f_number: v } }),
  },
  {
    key: "pupil",
    label: "entrance pupil",
    unit: "mm",
    min: -1e6,
    scale: 1e3,
    get: (o) => o.lens.entrance_pupil_m ?? 0,
    set: (o, v) => ({ ...o, lens: { ...o.lens, entrance_pupil_m: v } }),
  },
  {
    key: "tilt_x",
    label: "tilt x",
    unit: "deg",
    min: -45,
    scale: 180 / Math.PI,
    get: (o) => tiltOf(o)[0],
    set: (o, v) => ({ ...o, tilt_rad: [v, tiltOf(o)[1]] }),
  },
  {
    key: "tilt_y",
    label: "tilt y",
    unit: "deg",
    min: -45,
    scale: 180 / Math.PI,
    get: (o) => tiltOf(o)[1],
    set: (o, v) => ({ ...o, tilt_rad: [tiltOf(o)[0], v] }),
  },
  {
    key: "focal",
    label: "focal length",
    unit: "mm",
    min: 0.1,
    scale: 1e3,
    statedOnly: true,
    get: (o) => o.lens.focal_length_m,
    set: (o, v) => ({ ...o, lens: { ...o.lens, focal_length_m: v } }),
  },
  {
    key: "pitch",
    label: "pixel pitch",
    unit: "µm",
    min: 0.1,
    scale: 1e6,
    statedOnly: true,
    get: (o) => o.sensor.pixel_pitch_m,
    set: (o, v) => ({ ...o, sensor: { ...o.sensor, pixel_pitch_m: v } }),
  },
];

/** The kernel's `BlurPreview` for `camera` under `doc`; null when it is not blurred. */
export function previewSettings(doc: BlurDoc, camera: string) {
  const entry = doc.blur[camera];
  if (!entry) return null;
  return {
    wavelength_nm: doc.wavelength_nm,
    blur: entry,
    optics: doc.optics[camera] ?? null,
  };
}
