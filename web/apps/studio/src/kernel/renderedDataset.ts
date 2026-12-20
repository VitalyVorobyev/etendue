/**
 * A rendered dataset on disk, as the desktop shell reads it for the camera wall
 * (`src-tauri/src/datasets.rs`): its captures, which cameras have images of which, what the
 * detector found against the ground truth, what the render was exposed and lit with, and a
 * calibration's per-camera reprojection RMS. These types mirror the Rust ones.
 */

import { invoke } from "@tauri-apps/api/core";

import type { CameraSummary, Dataset } from "./native";

/** An SE3 as the wire format writes it. */
export interface WirePose {
  rotation: [number, number, number, number];
  translation: [number, number, number];
}

/** One capture of a dataset. */
export interface CaptureEntry {
  id: string;
  /** The baked sample it was taken at. */
  sample: number;
  t: number;
  /** Where the target was, to tell a dataset of another scenario. */
  worldSe3Target: WirePose;
}

/** The images of one camera, by capture id. */
export interface CameraImages {
  camera: string;
  target: string[];
  laser: string[];
}

/** `etendue_synth::photometry::ResolvedExposure`. */
export interface ResolvedExposure {
  exposure_s: number;
  clamped?: string;
}

/** One camera of `photometric_report.json`. */
export interface CameraExposure {
  camera: string;
  exposure: ResolvedExposure;
  gain_dn_per_electron: number;
  bits: number;
  saturated_fraction?: number | null;
  laser_saturated_fraction?: number | null;
}

/** `photometric_report.json`: what a photometric render exposed with. */
export interface PhotometricReport {
  wavelength_nm: number;
  lens_transmission: number;
  exposure: { type: "fixed"; exposure_s: number } | { type: "auto"; fill?: number; min_s: number; max_s: number };
  laser_frame?: { exposure_s: number; gain?: number } | null;
  cameras: CameraExposure[];
}

/** A light as the render lit the scene. */
export interface RenderLight {
  id: string;
  power_w: number;
}

/** A calibration's reprojection residuals of one camera. */
export interface CameraRms {
  camera: string;
  rmsPx: number;
  points: number;
}

/** A dataset folder, read (`DatasetIndex`). */
export interface DatasetIndex {
  output: string;
  /** When its ground truth was written, ms since the epoch. */
  writtenMs?: number | null;
  cameras: string[];
  target: string;
  points: number;
  views: number;
  visible: number;
  /** Per camera, the target points in view over all its views: what a detector is expected to find. */
  inView: { camera: string; points: number }[];
  captures: CaptureEntry[];
  images: CameraImages[];
  detector: string | null;
  detection: CameraSummary[];
  stripeMethod: string | null;
  photometric: PhotometricReport | null;
  render: { samples: number; lights: RenderLight[] } | null;
  calibration: CameraRms[];
  problems: string[];
}

/** A target point at a pixel (`etendue_cli::detect::Feature`). */
export interface PointAt {
  point: number;
  pixel: [number, number];
}

/** `etendue_cli::detect::Check`, the labels of one view against the truth. */
export interface ViewCheck {
  visible?: number;
  matched: number;
  mislabelled: number;
  unmatched: number;
  rms_px: number;
  max_px: number;
}

/** `etendue_cli::detect::laser::StripeCheck`. */
export interface StripeCheck {
  points: number;
  matched: number;
  outliers: number;
  rms_px: number;
  max_px: number;
  mean_px: number;
}

/** One camera at one capture (`ViewMarks`). */
export interface ViewMarks {
  camera: string;
  /** The target points the camera sees. */
  truth: PointAt[];
  /** Those a mesh of the scene hides. */
  blocked: number;
  detected: PointAt[];
  status: string | null;
  reason: string | null;
  check: ViewCheck | null;
  stripeTruth: [number, number][];
  stripe: [number, number][];
  stripeCheck: StripeCheck | null;
}

/** One capture, every camera. */
export interface CaptureMarks {
  capture: string;
  views: ViewMarks[];
}

/** Read the dataset in `dir`. Rejects when it has no ground truth. */
export function datasetIndex(dir: string): Promise<DatasetIndex> {
  return invoke<DatasetIndex>("dataset_index", { dir });
}

/** What every camera of capture `capture` of the dataset in `dir` shows. */
export function datasetCapture(dir: string, capture: string): Promise<CaptureMarks> {
  return invoke<CaptureMarks>("dataset_capture", { dir, capture });
}

/** The dataset `index` describes, as the studio keeps a generated one (`run` names this reading). */
export function datasetFromIndex(index: DatasetIndex, run: string): Dataset {
  const rendered = index.images.filter((c) => c.target.length > 0 || c.laser.length > 0);
  const images = index.images.reduce((n, c) => n + c.target.length, 0);
  return {
    output: index.output,
    gt: { captures: index.captures.length, views: index.views, visible: index.visible, points: index.points },
    render: rendered.length > 0 ? { images, cameras: rendered.map((c) => c.camera) } : null,
    detector: index.detector,
    detection: index.detection,
    run,
  };
}
