/**
 * The Real workspace's replay commands (`src-tauri/src/replay.rs`, on `etendue real replay`'s
 * library code, P24e): a kept real run replayed under a light table, and a kept replay's images.
 * Desktop only.
 *
 * The cell and the report are generated from `schemas/photometric_cell.schema.json` and
 * `schemas/replay_report.schema.json` (`etendue_cli::real::PhotometricCell`, `ReplayReport`); the
 * images mirror `etendue_cli::real::ReplayImage`.
 */

import { Channel, invoke } from "@tauri-apps/api/core";

import type { Progress } from "./native";
import type { RealOutcome } from "./real";
import type { PhotometricCell } from "./types/photometric-cell";
import type {
  CameraErrors,
  Closure,
  CoverModel,
  ReplayCalibration,
  ReplayCamera,
  ReplayReport,
  ResidualStats,
  StationGeometry,
} from "./types/replay-report";

export type {
  CameraErrors,
  Closure,
  CoverModel,
  PhotometricCell,
  ReplayCalibration,
  ReplayCamera,
  ReplayReport,
  ResidualStats,
  StationGeometry,
};

/** The file of a replay's report in its folder (`etendue_cli::real::REPLAY_REPORT`). */
export const REPLAY_REPORT = "replay_report.json";
/** The cell a replay ran, in its folder. */
export const REPLAY_CELL = "cell.json";

/** A detected feature, and where the replay's calibration projects it (`DetectedFeature`). */
export interface DetectedFeature {
  pixel: [number, number];
  projected?: [number, number];
}

/** One rendered image of a replay (`ReplayImage`). */
export interface ReplayImage {
  camera: string;
  capture: string;
  /** Relative to the replay's folder. */
  image: string;
  /** `[width, height]`, pixels. */
  size: [number, number];
  /** The true pixels of the target points the camera sees. */
  truth: [number, number][];
  detected: DetectedFeature[];
}

/** What the studio asks to replay (`ReplayRequest`). */
export interface ReplayRequest {
  /** The real run's folder. */
  run: string;
  /** The replay's folder name under the dataset's `replays/`. */
  name: string;
  cell: PhotometricCell;
  /** The file the cell was read from: its library files are relative to it. */
  origin: string | null;
  cpu: boolean;
  coverModel: CoverModel | null;
}

/** A replay, done (`Replayed`). */
export interface Replayed {
  folder: string;
  report: ReplayReport;
}

/** Replay a kept real run under a light table, kept beside it as `replays/<name>/`. */
export function realReplay(
  runId: string,
  request: ReplayRequest,
  onProgress: (p: Progress) => void,
): Promise<RealOutcome<Replayed>> {
  const c = new Channel<Progress>();
  c.onmessage = onProgress;
  return invoke("real_replay", { runId, request, onProgress: c });
}

/** The images of the replay kept in `folder`, with their detections. */
export function realReplayImages(folder: string): Promise<ReplayImage[]> {
  return invoke<ReplayImage[]>("real_replay_images", { folder });
}
