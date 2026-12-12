/**
 * The photometric cell a replay runs (`cell.json`, `etendue_cli::real::PhotometricCell`, P24e):
 * its default (`examples/cell_table.json`, the calib-light recommendation), what the panel checks
 * before the native side does, the cover a calibration may model, and the cell's library files.
 *
 * The panel edits the document itself, in SI as stored: a cell read and not edited is written
 * back unchanged (`cellText`). The checks mirror the document's own (`resolve` in
 * `crates/etendue-cli/src/real/replay/document.rs`) and the photometry's documented ranges; the
 * native side remains the authority, and its error is shown when it refuses.
 */

import { jsonText } from "../../io/export";
import type { Project } from "../../io/project";
import type { CoverModel } from "../../kernel/replay";
import type { PhotometricCell, SensorPart, SurfaceSpec } from "../../kernel/types/photometric-cell";

export type { PhotometricCell, SensorPart, SurfaceSpec };

/** The cell format this build writes (`CELL_VERSION`). */
export const CELL_VERSION = 1;

/** `examples/cell_table.json`: a 125–350 mm table at 405 nm, the E-Ink panel, auto exposure. */
export const DEFAULT_CELL: PhotometricCell = {
  version: 1,
  table: { inner_radius_m: 0.125, outer_radius_m: 0.35, power_w: 2.0, placement: "auto" },
  wavelength_nm: 405,
  lens_transmission: 0.9,
  sensor: { pixel_pitch_m: 0.000005, resolution: [640, 480], well_depth_e: 20000, read_noise_e: 7, peak_qe: 0.5 },
  optics: { f_number: 4 },
  exposure: { type: "auto", fill: 0.7, min_s: 0.00001, max_s: 0.1 },
  target: "as_captured",
  surface: "library/targets/eink_ed103tc2_antiglare.json",
  render: { samples: 256, bits: 8, noise: "on" },
};

/** The defaults the document takes for a field left out (`document.rs`). */
export const TABLE_DEFAULTS = { inner_radius_m: 0.125, outer_radius_m: 0.35 } as const;
export const RENDER_DEFAULTS = { samples: 256, bits: 8, noise: "on" } as const;
/** The automatic exposure's fill when left out (`photometry::DEFAULT_FILL`). */
export const DEFAULT_FILL = 0.7;

/** A cell as the studio writes it: pretty JSON with a final newline. */
export function cellText(cell: PhotometricCell): string {
  return jsonText(cell);
}

/** `text` as a cell: JSON, an object, of this format's version. The native side checks the rest. */
export function parseCell(text: string): PhotometricCell {
  const value = JSON.parse(text) as unknown;
  if (typeof value !== "object" || value === null || Array.isArray(value)) {
    throw new Error("a photometric cell is a JSON object");
  }
  const version = (value as { version?: unknown }).version;
  if (version !== CELL_VERSION) {
    throw new Error(`unsupported cell version ${String(version)} (this build reads ${CELL_VERSION})`);
  }
  return value as PhotometricCell;
}

/** The field a problem is about: a key of the panel's inputs. */
export type CellField =
  | "inner"
  | "outer"
  | "power"
  | "ambient"
  | "wavelength"
  | "transmission"
  | "fNumber"
  | "focus"
  | "pitch"
  | "sensorPitch"
  | "resolution"
  | "exposure"
  | "fill"
  | "exposureRange"
  | "samples"
  | "bits"
  | "white"
  | "black"
  | "cover";

const positive = (v: number | null | undefined) => v != null && Number.isFinite(v) && v > 0;
const nonNegative = (v: number | null | undefined) => v != null && Number.isFinite(v) && v >= 0;

/**
 * What is wrong with `cell`, by field, as the document refuses it. `surface` is the cell's surface
 * resolved (`null` when it is a file not read here).
 */
export function cellProblems(cell: PhotometricCell, surface: SurfaceSpec | null): Partial<Record<CellField, string>> {
  const out: Partial<Record<CellField, string>> = {};
  const inner = cell.table.inner_radius_m ?? TABLE_DEFAULTS.inner_radius_m;
  const outer = cell.table.outer_radius_m ?? TABLE_DEFAULTS.outer_radius_m;
  if (!nonNegative(inner)) out.inner = "The inner radius must be ≥ 0.";
  if (!(outer > inner)) out.outer = "The outer radius must be larger than the inner.";
  if (!nonNegative(cell.table.power_w)) out.power = "The table's power must be ≥ 0 (0: off).";
  if (!nonNegative(cell.ambient_radiance ?? 0)) out.ambient = "Ambient radiance must be ≥ 0.";
  if (!positive(cell.wavelength_nm)) out.wavelength = "The wavelength must be > 0.";
  const t = cell.lens_transmission ?? 1;
  if (!(t > 0 && t <= 1)) out.transmission = "The lens transmission is in (0, 1].";
  if (!positive(cell.optics.f_number)) out.fNumber = "The f-number must be > 0.";
  if (cell.optics.focus_distance_m != null && !positive(cell.optics.focus_distance_m)) {
    out.focus = "The focus distance must be > 0.";
  }
  if (cell.optics.pixel_pitch_m != null && !positive(cell.optics.pixel_pitch_m)) {
    out.pitch = "The pixel pitch must be > 0.";
  }
  if (typeof cell.sensor === "object") {
    if (!positive(cell.sensor.pixel_pitch_m)) out.sensorPitch = "The sensor's pixel pitch must be > 0.";
    const [w, h] = cell.sensor.resolution;
    if (!(Number.isInteger(w) && Number.isInteger(h) && w > 0 && h > 0)) {
      out.resolution = "The resolution is a whole number of pixels, > 0.";
    }
  }
  const e = cell.exposure;
  if (e.type === "fixed") {
    if (!positive(e.exposure_s)) out.exposure = "The exposure must be > 0.";
  } else {
    const fill = e.fill ?? DEFAULT_FILL;
    if (!(fill > 0 && fill <= 1)) out.fill = "The fill is a share of the full well, in (0, 1].";
    if (!positive(e.min_s) || !(e.max_s >= e.min_s)) {
      out.exposureRange = "The range needs 0 < shortest ≤ longest.";
    }
  }
  const r = cell.render ?? {};
  const samples = r.samples ?? RENDER_DEFAULTS.samples;
  if (!(Number.isInteger(samples) && samples > 0)) out.samples = "Samples are a whole number, > 0.";
  const bits = r.bits ?? RENDER_DEFAULTS.bits;
  if (!(Number.isInteger(bits) && bits >= 1 && bits <= 16)) out.bits = "The bit depth is in 1 … 16.";
  if (surface) {
    if (!(surface.white_reflectance >= 0 && surface.white_reflectance <= 1)) {
      out.white = "The white reflectance is in [0, 1].";
    }
    if (!(surface.black_reflectance >= 0 && surface.black_reflectance <= surface.white_reflectance)) {
      out.black = "The black reflectance is in [0, white].";
    }
    const c = surface.cover;
    if (c && (!positive(c.thickness_m) || !((c.refractive_index ?? 1.5) > 1))) {
      out.cover = "A cover needs a thickness > 0 and an index > 1.";
    }
  }
  return out;
}

/** The workflows a replay poses its cell by (`replay` in `real/replay/mod.rs`). */
const REPLAYABLE = new Set(["single_cam_handeye", "rig_handeye", "rig_handeye_laserline"]);

/** Why a run of `topology` cannot be replayed, as the CLI refuses it; `null` if it can. */
export function replayRefusal(topology: string): string | null {
  return REPLAYABLE.has(topology)
    ? null
    : `A ${topology} run cannot be replayed: a replay poses the cell by the robot poses of a hand-eye calibration (single_cam_handeye, rig_handeye, rig_handeye_laserline).`;
}

/** The cover model the CLI takes when none is given: `stated` with a cover in the cell, else `none`. */
export function defaultCoverModel(hasCover: boolean): CoverModel {
  return hasCover ? "stated" : "none";
}

/**
 * Why `model` cannot calibrate a replay of `topology` with (`hasCover`) or without a cover in the
 * cell, as the CLI refuses it; `null` if it can, or if whether the cell has a cover is not known
 * here (`hasCover` null: the native side decides).
 */
export function coverModelRefusal(model: CoverModel, hasCover: boolean | null, topology: string): string | null {
  if (model === "none" || hasCover === null) return null;
  if (!hasCover) return `Cover model ${model} needs a cover in the target's surface.`;
  if (topology === "single_cam_handeye") {
    return "calibration-rs 1.1.0's single-camera hand-eye workflow models no cover: replay this run with cover model none.";
  }
  return null;
}

/** A library file a cell names (`library/<folder>/<id>.json`) as the project's reference (`<folder>/<id>`). */
export function libraryRef(file: string): string | null {
  const m = /(?:^|[\\/])library[\\/]([a-z]+)[\\/]([^\\/]+)\.json$/.exec(file);
  return m ? `${m[1]}/${m[2]}` : null;
}

/** The surface a cell's file names, from `project`'s library; `null` if it is not one of its items. */
export function librarySurface(file: string, project: Project | null): SurfaceSpec | null {
  const ref = libraryRef(file);
  return (ref ? project?.library.get(ref)?.target?.surface : null) ?? null;
}

/** The sensor a cell's file names, from `project`'s library; `null` if it is not one of its items. */
export function librarySensor(file: string, project: Project | null): SensorPart | null {
  const ref = libraryRef(file);
  const s = ref ? project?.library.get(ref)?.sensor : null;
  return s ?? null;
}

/** `file`, named relative to the folder `from`, as an absolute path (unchanged if it is one). */
export function absoluteFile(file: string, from: string): string {
  if (/^([a-zA-Z]:)?[\\/]/.test(file)) return file;
  return `${from.replace(/[\\/]+$/, "")}/${file}`;
}

/**
 * `cell` moved from the folder `from` to the folder `to`: a library file it names relative to
 * `from` is named by its absolute path, unless the two folders are one.
 */
export function moveCell(cell: PhotometricCell, from: string, to: string): PhotometricCell {
  const same = from.replace(/[\\/]+$/, "") === to.replace(/[\\/]+$/, "");
  if (same) return cell;
  const out = { ...cell };
  if (typeof out.sensor === "string") out.sensor = absoluteFile(out.sensor, from);
  if (typeof out.surface === "string") out.surface = absoluteFile(out.surface, from);
  return out;
}

/** A replay's name: a folder name of letters, digits, `-`, `_` and `.`, not starting with a dot. */
export function nameProblem(name: string): string | null {
  return /^[A-Za-z0-9_-][A-Za-z0-9._-]{0,63}$/.test(name)
    ? null
    : "Up to 64 letters, digits, -, _ or ., not starting with a dot.";
}
