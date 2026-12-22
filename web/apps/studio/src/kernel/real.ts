/**
 * The Real workspace's native commands (`src-tauri/src/real.rs`, on `etendue real`'s library code,
 * P20e): a real dataset calibrated by etendue or read from calibration-rs's export of it, its twin
 * against it, and the planner's split-half check on its poses. Desktop only.
 *
 * The twin report's types are generated from `schemas/real_twin.schema.json` (the Rust
 * `etendue_cli::real::TwinReport`, the file `etendue real twin` writes); the others mirror the
 * shell's and `etendue_cli::real::SplitHalf`.
 */

import type { BakedScenario, SceneSpec } from "@etendue/wasm";
import { Channel, invoke } from "@tauri-apps/api/core";

import type { Progress } from "./native";
import type {
  CameraVersus,
  Calibration,
  Estimated,
  MapBin,
  ParamVersus,
  ResidualMap,
  TwinReport,
  ViewStat,
  ViewVersus,
  Whiteness,
} from "./types/real-twin";

export type {
  CameraVersus,
  Calibration,
  Estimated,
  MapBin,
  ParamVersus,
  ResidualMap,
  TwinReport,
  ViewStat,
  ViewVersus,
  Whiteness,
};

/** The file of a twin's report in its run folder (`etendue_cli::real::TWIN_REPORT`). */
export const TWIN_REPORT = "twin_report.json";

/** A dataset `local/datasets.toml` names, or a public one it does not (`found` false). */
export interface LocalDataset {
  id: string;
  found: boolean;
}

/** A real dataset's calibration, kept (`RealCalibrated`). */
export interface RealCalibrated {
  /** The real run's folder. */
  run: string;
  dataset: string;
  topology: string;
  usable_views: number;
  total_views: number;
  /** Read from calibration-rs's export rather than calibrated. */
  imported: boolean;
}

/** The planner's noise model (`etendue_synth::plan::NoiseModel`). */
export interface NoiseModel {
  pixel_sigma_px: number;
  robot?: { rot_sigma_rad: number; trans_sigma_m: number };
  /** The per-view error term `k` (absent: 1, white views). */
  view_scatter?: number;
}

/** One split's halves (`SplitRow`). */
export interface SplitRow {
  split: string;
  views: [number, number];
  measured_mm: number;
  predicted_mm: number;
}

/** A parameter group's σ (`GroupRow`). */
export interface GroupRow {
  group: string;
  unit: string;
  parameters: number;
  planner: number | null;
  real: number | null;
  split_half: number | null;
  real_ratio: number | null;
  split_ratio: number;
}

/** `etendue real split-half`'s report, with its parameter groups and the planner's ratio. */
export interface SplitHalfView {
  procedure: string;
  views: number;
  model: NoiseModel;
  white_model?: NoiseModel;
  planner_mm: number;
  planner_white_mm?: number;
  planner_exact_robot_mm: number;
  real_mm: number | null;
  view_scatter: number | null;
  split_half_mm: number;
  splits: SplitRow[];
  failed: string[];
  groups: GroupRow[];
  /** The planner's system σ over the split-half σ. */
  ratio: number;
}

/** A dataset's runs kept in the datasets folder. */
export interface KeptReal {
  name: string;
  folder: string;
  real: boolean;
  twin: boolean;
  split_half: boolean;
  /** The replays kept under `replays/`, by name (P24e). */
  replays: string[];
}

/** How a native run ended. */
export type RealOutcome<T> = ({ kind: "ok" } & T) | { kind: "cancelled" } | { kind: "failed"; message: string };

/** The datasets `local/datasets.toml` names. */
export function realDatasets(): Promise<LocalDataset[]> {
  return invoke<LocalDataset[]>("real_datasets");
}

/** Pick a dataset folder, or (`export`) calibration-rs's export of a calibration; `null` if cancelled. */
export function pickReal(title: string, exportFile: boolean): Promise<string | null> {
  return invoke<string | null>("pick_real", { title, export: exportFile });
}

function channel(onProgress: (p: Progress) => void): Channel<Progress> {
  const c = new Channel<Progress>();
  c.onmessage = onProgress;
  return c;
}

/** Calibrate `dataset` (an id or a picked folder), or read `exportPath`, its calibration-rs export. */
export function realCalibrate(
  runId: string,
  dataset: string,
  exportPath: string | null,
  onProgress: (p: Progress) => void,
): Promise<RealOutcome<RealCalibrated>> {
  return invoke("real_calibrate", { runId, dataset, export: exportPath, onProgress: channel(onProgress) });
}

/** The twin of the real run in `run`, over `trials` seeded trials. */
export function realTwin(
  runId: string,
  run: string,
  trials: number,
  seed: number,
  onProgress: (p: Progress) => void,
): Promise<RealOutcome<TwinReport>> {
  return invoke("real_twin", { runId, run, trials, seed, onProgress: channel(onProgress) });
}

/** The planner's split-half check of the real run in `run`. */
export function realSplitHalf(
  runId: string,
  run: string,
  random: number,
  seed: number,
  onProgress: (p: Progress) => void,
): Promise<RealOutcome<SplitHalfView>> {
  return invoke("real_split_half", { runId, run, random, seed, onProgress: channel(onProgress) });
}

/** The real runs kept in the datasets folder. */
export function realKept(): Promise<KeptReal[]> {
  return invoke<KeptReal[]>("real_kept");
}

/** The split-half check kept in the dataset folder `folder`, if any. */
export function realKeptSplitHalf(folder: string): Promise<SplitHalfView | null> {
  return invoke<SplitHalfView | null>("real_kept_split_half", { folder });
}

/** A text file the studio may read (a kept run's, in the datasets folder). */
export function readText(path: string): Promise<string> {
  return invoke<string>("read_text", { path });
}

export type ImportedKind = "dataset" | "scene" | "calibration_export" | "project";

/** A project found on this computer (`DiscoveredProject`): `source` is `local`, `examples` or `imported`. */
export interface DiscoveredProject {
  name: string;
  path: string;
  source: string;
  /** How many cells it has. */
  cells: number;
  goal?: string | null;
  outcome?: string | null;
}

/** What a cell's dataset has to show (`CellResult`). */
export interface CellResult {
  cell: string;
  /** One of its images of the target, an absolute path. */
  image: string | null;
  images: number;
  /** Features the detector found in them. */
  features: number | null;
  /** The kept calibration's mean reprojection error, px. */
  reprojectionPx: number | null;
}

/** The kept results of `cells` in the project folder `project`: those that have any (desktop app). */
export function cellResults(project: string, cells: string[]): Promise<CellResult[]> {
  return invoke<CellResult[]>("cell_results", { project, cells });
}

export interface ImportedItem {
  id: string;
  name: string;
  kind: ImportedKind;
  path: string;
  export_path?: string;
}

export interface RealScenePreview {
  label: string;
  scene: SceneSpec;
  baked: BakedScenario;
}

/** Imported private datasets, scenes, and calibration exports saved in the desktop shell. */
export function importedItems(): Promise<ImportedItem[]> {
  return invoke<ImportedItem[]>("imported_items");
}

/** Import and persist a path (`dataset.toml`, `dataset.json`, `calibration-rs` project/export, or `scene.json`). */
export function importPath(path: string): Promise<ImportedItem> {
  return invoke<ImportedItem>("import_path", { path });
}

/** Remove an imported item from the persistent desktop list. */
export function removeImported(path: string): Promise<void> {
  return invoke("remove_imported", { path });
}

/** Open the native file/folder picker to import a dataset, calibration project/export, or scene. */
export function pickAnyImport(title: string, directory = false): Promise<ImportedItem | null> {
  return invoke<ImportedItem | null>("pick_any_import", { title, directory });
}

/** Build a live 3D workcell preview scene and baked poses for a real calibration run or replay. */
export function realScenePreview(runOrReplay: string): Promise<RealScenePreview> {
  return invoke<RealScenePreview>("real_scene_preview", { runOrReplay });
}

/** The projects the desktop app finds: the data root's `local/projects/*`, the examples, the imported ones. */
export function discoverLocalProjects(): Promise<DiscoveredProject[]> {
  return invoke<DiscoveredProject[]>("discover_local_projects");
}
