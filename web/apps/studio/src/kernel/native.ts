/**
 * The native pipeline of the Tauri shell (`src-tauri`, on the `etendue_cli` library): dataset
 * generation — ground truth, Blender render, detection — with progress, Blender's status,
 * and scenarios from tool poses. The per-frame kernel stays `@etendue/wasm`
 * (`kernel/etendue.ts`). These types mirror the Rust ones in `src-tauri/src/pipeline.rs` and
 * `etendue_cli::{progress, gt, render, detect}`.
 */

import type {
  BankManifest,
  ObservationNoise,
  OpticsSpec,
  ProjectManifest,
  ScenarioSpec,
  SceneSpec,
  TargetSpec,
} from "@etendue/wasm";
import { Channel, invoke } from "@tauri-apps/api/core";

import { normalize } from "../io/tauri";
import type { BlurEntry } from "../simulate/rendered/documents";
import type {
  Estimate,
  FeatureResidual,
  Offsets,
  ParamStats,
  Plane,
  Predicted,
  QualityCheck,
  QualityReport,
  Report,
  Row,
  RowStats,
  Run,
  RunOptions,
  KeptRuns,
  StageSummary,
  StoredRun,
  UnreadableRun,
  Workflow,
} from "./types/kept-runs";

/** A pipeline step (`etendue_cli::progress::Stage`). */
export type Stage = "ground_truth" | "render" | "resample" | "detect" | "calibrate";

/** A progress event (`etendue_cli::progress::Progress`). */
export type Progress = { kind: "step"; stage: Stage; done: number; total: number } | { kind: "log"; line: string };

/** What to generate (`DatasetRequest`). */
export interface DatasetRequest {
  /** The scene as edited; the run writes it into the output folder. */
  scene: SceneSpec;
  /** The scene file it came from, if any (its robot manifests resolve relative to it). */
  origin: string | null;
  scenario: ScenarioSpec;
  output: string;
  render: boolean;
  samples: number;
  supersample: number;
  sensor: string | null;
  cameras: string[];
  cpu: boolean;
  blender: string | null;
  allowBlenderVersion: boolean;
  /** Estimate a ring grid's centres with calibration-rs's photometric fit, not from the ellipses. */
  ringgridPhotometric?: boolean;
  /** The output is a scratch folder used again: its former images are removed first. */
  scratch?: boolean;
  /** calibration-rs's `[detector]` section given whole; it replaces `ringgridPhotometric`. */
  detector?: DetectorSection;
  /** Make the render from one of these folders' where it differs only in the light or the exposure, and keep it to
   * make others from; `only`: end with `needs_render` rather than start Blender. */
  reuse?: { from: string[]; only: boolean };
  /** Render photometrically with this document and these overrides (no `sensor` then). */
  photometric?: PhotometricRequest;
}

/** A photometric render (`src-tauri/src/photometric.rs`): the document, and what overrides it. */
export interface PhotometricRequest {
  /** Absent: a typical camera where the cell's cameras have a lens and it has light, else a picture. */
  document?: string;
  exposureS?: number;
  gainDnPerElectron?: number;
  laserExposureS?: number;
  laserGain?: number;
  /** The document's `blur` map as the blur fold holds it, replacing the document's (a camera left out is sharp). */
  blur?: Record<string, BlurEntry>;
  /** The document's `optics` map as the blur fold holds it, replacing the document's. */
  optics?: Record<string, OpticsSpec>;
}

/** Detect again in a rendered dataset (`DetectRequest`). */
export interface DetectRequest {
  /** The dataset's folder. */
  output: string;
  ringgridPhotometric?: boolean;
  /** As `DatasetRequest.detector`. */
  detector?: DetectorSection;
}

/** calibration-rs's `[detector]` section, as far as a detection of one image reads it. */
export interface DetectorSection {
  ringgrid?: { center_method?: "ellipse" | "photometric"; min_confidence?: number };
  chess_corners?: {
    strategy?: "chess" | "radon";
    refiner?: CornerRefiner;
    threshold_value?: number;
    min_corner_strength?: number;
  };
}

/** How a corner is placed to sub-pixel accuracy: one of the three, with its own settings. */
export type CornerRefiner =
  | { saddle_point: { radius?: number; det_margin?: number; max_offset?: number; min_abs_det?: number } }
  | { radon_locator: { max_distance_px?: number; threshold_value?: number; on_unmatched?: "drop" | "keep_chess" } }
  | { center_of_mass: Record<string, never> };

/** What etendue detects a target with when nothing else is asked (`etendue_cli::detect::DefaultSettings`). */
export interface DefaultDetector {
  kind: string;
  settings: DetectorSection;
  /** Its detector takes only how corners are found and placed, not the thresholds. */
  cornersOnly: boolean;
  /** The corner response threshold when none is given, by strategy. */
  thresholds: { chess: number; radon: number };
}

/** The settings `target` is detected with by default; rejects for a target nothing detects. */
export function defaultDetector(target: TargetSpec["geometry"]): Promise<DefaultDetector> {
  return invoke<DefaultDetector>("default_detector", { target });
}

/** `etendue_cli::gt::GtSummary`. */
export interface GtSummary {
  captures: number;
  views: number;
  visible: number;
  points: number;
}

/** `etendue_cli::render::RenderSummary`. */
export interface RenderSummary {
  images: number;
  cameras: string[];
  /** Made from a kept render, without Blender. */
  reused?: boolean;
}

/** `etendue_cli::detect::CameraSummary`. */
export interface CameraSummary {
  camera: string;
  views: number;
  ok: number;
  no_board: number;
  partial: number;
  ambiguous: number;
  /** Views whose grid was found but not identified (marker ids, PuzzleBoard code). */
  undecoded: number;
  points: number;
  /** Ground-truth points in view, and how many of them a detection matched. */
  visible: number;
  matched: number;
  mislabelled: number;
  unmatched: number;
  /** Labelled corners that name no point of the target. */
  off_board: number;
  /** The mean offset of the matched detections from the truth, and its length. */
  bias_x_px: number;
  bias_y_px: number;
  bias_px: number;
  /** Their scatter about that mean, and the median and 95th percentile of the distance. */
  std_px: number;
  median_px: number;
  p95_px: number;
  rms_px: number;
  max_px: number;
}

/** What a run produced (`Dataset`). */
export interface DatasetSummary {
  output: string;
  gt: GtSummary;
  render: RenderSummary | null;
  /** The detector that ran, as `features.json` names it. */
  detector?: string | null;
  detection: CameraSummary[];
}

/** How a detection of a rendered dataset ended (`DetectOutcome`). */
export type DetectOutcome =
  | { kind: "ok"; output: string; detector: string; detection: CameraSummary[] }
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

/** A generated dataset, with the run that made it (its images' URLs change per run). */
export interface Dataset extends DatasetSummary {
  run: string;
}

/** The end of a run (`Outcome`). */
export type Outcome =
  | ({ kind: "ok" } & DatasetSummary)
  | { kind: "cancelled" }
  /** `DatasetRequest.reuse.only`: no kept render can show it. */
  | { kind: "needs_render" }
  | { kind: "failed"; message: string };

/** Blender as the shell finds it (`BlenderStatus`). */
export interface BlenderStatus {
  found: boolean;
  exe: string;
  version: string | null;
  pin: string | null;
  message: string | null;
}

/** Where the shell finds the examples and the robot library, and where datasets go by default. */
export interface DataRoot {
  /** The checkout (a development build) or the app's bundled resources. */
  root: string;
  /** The default parent of dataset folders: the checkout's `target/studio`, else `Documents/etendue`. */
  datasets: string;
}

/** The data root, if the shell has one. */
export async function dataRoot(): Promise<DataRoot | null> {
  const found = await invoke<DataRoot | null>("data_root");
  return found === null ? null : { root: normalize(found.root), datasets: normalize(found.datasets) };
}

/** Whether `path` is an existing file. */
export function pathExists(path: string): Promise<boolean> {
  return invoke<boolean>("path_exists", { path });
}

/** Blender's status for a scene in `sceneDir`. */
export function blenderStatus(sceneDir: string | null, exe: string | null = null): Promise<BlenderStatus> {
  return invoke<BlenderStatus>("blender_status", { exe, sceneDir });
}

/** Run `request` as `runId`, calling `onProgress` for every event. */
export function generateDataset(
  runId: string,
  request: DatasetRequest,
  onProgress: (p: Progress) => void,
): Promise<Outcome> {
  const channel = new Channel<Progress>();
  channel.onmessage = onProgress;
  return invoke<Outcome>("generate_dataset", { runId, request, onProgress: channel });
}

/** Detect again in a rendered dataset as `runId`, without rendering. */
export function detectDataset(
  runId: string,
  request: DetectRequest,
  onProgress: (p: Progress) => void,
): Promise<DetectOutcome> {
  const channel = new Channel<Progress>();
  channel.onmessage = onProgress;
  return invoke<DetectOutcome>("detect_dataset", { runId, request, onProgress: channel });
}

export type { ObservationNoise };

/*
 * The documents `etendue calibrate` writes, as the desktop shell passes them on: generated from
 * their JSON Schemas (`schemas/kept_runs.schema.json`, from the `etendue-cli::calibrate` types)
 * by `bun run generate:types`. Named here as the studio reads them.
 */

/** How a dataset is calibrated (`RunOptions`). */
export type CalibrateOptions = RunOptions;
/** One compared quantity: its error against the truth, and the gate's limit if it has one. */
export type CalibrationRow = Row;
/** The calibration-rs workflow a dataset was solved with. */
export type CalibrationWorkflow = Workflow;
/** A calibration and its comparison with the truth. */
export type CalibrationReport = Report;
/** calibration-rs's predicted σ of each parameter. */
export type PredictedUncertainty = Predicted;
/** A judgment of calibration-rs's quality report. */
export type QualityVerdict = QualityReport["verdict"];
/** What a calibration found. */
export type CalibrationEstimate = Estimate;
/** Where the estimate is relative to the truth. */
export type CalibrationOffsets = Offsets;
/** What a calibration run found. */
export type CalibrationRun = Run;
export type {
  FeatureResidual,
  KeptRuns,
  ParamStats,
  Plane,
  QualityCheck,
  QualityReport,
  RowStats,
  StageSummary,
  StoredRun,
  UnreadableRun,
};

export type CalibrationOutcome =
  | ({ kind: "ok" } & CalibrationRun)
  | { kind: "cancelled" }
  | { kind: "failed"; message: string };

/** Calibrate the dataset in `dir` as `runId`, keeping the run in folder `keep` (config, report, result). */
export function calibrateDataset(
  runId: string,
  dir: string,
  options: CalibrateOptions,
  keep: string,
  onProgress: (p: Progress) => void,
): Promise<CalibrationOutcome> {
  const channel = new Channel<Progress>();
  channel.onmessage = onProgress;
  return invoke<CalibrationOutcome>("calibrate_dataset", { runId, dir, options, keep, onProgress: channel });
}

/** The runs kept in `folder`, one subfolder each, by name, and those that do not read, with why. */
export function calibrationRuns(folder: string): Promise<KeptRuns> {
  return invoke<KeptRuns>("calibration_runs", { folder });
}

/** Ask run `runId` to stop; `true` if it was still running. */
export function cancelRun(runId: string): Promise<boolean> {
  return invoke<boolean>("cancel_run", { runId });
}

/** A stop-and-shoot scenario for `robot` from a poses file. */
export function scenarioFromPoses(path: string, robot: string, speedScale = 0.5): Promise<ScenarioSpec> {
  return invoke<ScenarioSpec>("scenario_from_poses", { path, robot, speedScale });
}

/**
 * Pick JSON files (a scene, optionally its scenario). The dialog runs in the shell, which then
 * lets the studio read the picked files' folders (and a scene's robot folders), and nothing
 * else outside the checkout.
 */
export async function pickJsonFiles(title: string, multiple: boolean): Promise<string[]> {
  const picked = await invoke<string[]>("pick", { title, multiple, directory: false });
  return picked.map(normalize);
}

/** Pick a directory (it becomes readable and writable for the studio). */
export async function pickDirectory(title: string): Promise<string | null> {
  const [picked] = await invoke<string[]>("pick", { title, multiple: false, directory: true });
  return picked === undefined ? null : normalize(picked);
}

/**
 * Ask where to save a file named `name` (filtered to `extensions`, starting in `dir`). The chosen
 * folder becomes writable for the studio. `null` if cancelled.
 */
export async function saveDialog(
  title: string,
  name: string,
  extensions: string[],
  dir: string | null = null,
): Promise<string | null> {
  const path = await invoke<string | null>("save_dialog", { title, name, extensions, dir });
  return path === null ? null : normalize(path);
}

/** Write a text file in a folder the user chose (a save dialog, a pick) or the datasets folder. */
export function writeText(path: string, text: string): Promise<void> {
  return invoke<void>("write_text", { path, text });
}

/** Remove a file in a writable folder (a library item renamed or deleted). Folders are refused. */
export function removeFile(path: string): Promise<void> {
  return invoke<void>("remove_file", { path });
}

/**
 * Save a scene (and its scenario) to files in writable folders. The scene's robot manifest paths
 * are rewritten relative to its new folder (found relative to `from`, the folder it was read
 * from, else in the robot library). Returns the scene as written.
 */
export function saveScene(args: {
  scenePath: string;
  scene: SceneSpec;
  scenarioPath: string | null;
  scenario: ScenarioSpec | null;
  from: string | null;
}): Promise<SceneSpec> {
  return invoke<SceneSpec>("save_scene", args);
}

/**
 * Open the project folder `dir` (ADR 0009): the shell checks its `etendue-project.json` and makes
 * the folder readable and writable. Rejects for a folder without a valid manifest.
 */
export function openProjectDir(dir: string): Promise<ProjectManifest> {
  return invoke<ProjectManifest>("open_project", { dir });
}

/**
 * Open the user's bank (ADR 0010): the shell makes its folder a bank the first time and makes it
 * readable and writable. Returns the folder and its manifest.
 */
export async function openBankDir(): Promise<{ dir: string; manifest: BankManifest }> {
  const [dir, manifest] = await invoke<[string, BankManifest]>("open_bank");
  return { dir: normalize(dir), manifest };
}

/** What `export_motion` exports: the open cell as edited (`tools::ExportRequest`). */
export interface ExportRequest {
  scene: SceneSpec;
  /** The scene file it came from, if any (its robot manifests resolve relative to it). */
  origin: string | null;
  scenario: ScenarioSpec;
  /** The robot whose motion is exported (`null`: the scene's only robot). */
  robot: string | null;
  /** The folder the files go to (a writable one: picked in the studio). */
  folder: string;
}

/**
 * Export a scenario's motion into a folder as `etendue export` does, on the same library code:
 * `captures.csv`, `trajectory.csv`, `motion_report.json` and `scenario_resolved.json`. Resolves
 * with one line per file written; rejects with the CLI's error.
 */
export function exportMotion(request: ExportRequest): Promise<string[]> {
  return invoke<string[]>("export_motion", { request });
}

/** `etendue_cli::project::ProjectSummary`. */
export interface ProjectSummary {
  name: string;
  cells: number;
  /** Library items, by folder (`lenses`). */
  library: Record<string, number>;
  robots: number;
  /** Copies whose source in the bank has changed or gone: not problems. */
  notes: string[];
}

/** `etendue project check`'s findings (`tools::ProjectCheck`): none in `problems`, the project checks. */
export interface ProjectCheck {
  summary: ProjectSummary;
  problems: string[];
}

/** Check the project folder `dir` as `etendue project check` does. Rejects when its manifest does not read. */
export function checkProject(dir: string): Promise<ProjectCheck> {
  return invoke<ProjectCheck>("check_project", { dir });
}
