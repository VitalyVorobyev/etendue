/**
 * DO NOT EDIT: generated from schemas/*.schema.json by `bun run generate:types` (in web/).
 * The source of truth is the Rust types (`etendue-scene`, `etendue-cli::calibrate`).
 */

/**
 * How a calibration models a cover over the target (`--cover-model`).
 *
 * Where it is optional, `None` is the automatic choice: [`CoverModel::Stated`] when the dataset
 * (or a replay's cell) has a cover, [`CoverModel::None`] when it has none.
 */
export type CoverModel = "none" | "stated" | "estimate";
/**
 * Where a stage's starting value of an estimate comes from.
 */
export type Seed =
  | "nominal"
  | "truth"
  | {
      stage: string;
    };
/**
 * A robust loss, as calibration-rs names it.
 */
export type Loss =
  | {
      kind: "none";
    }
  | {
      kind: "huber";
      /**
       * Where the loss turns linear.
       */
      scale: number;
    }
  | {
      kind: "cauchy";
      /**
       * The scale.
       */
      scale: number;
    }
  | {
      kind: "arctan";
      /**
       * The scale.
       */
      scale: number;
    };
/**
 * Why a camera of a distortion-aware run kept its plain detections.
 */
export type LensFallback =
  | {
      /**
       * The checks that failed.
       */
      checks: CheckKind[];
      reason: "quality_failed";
    }
  | {
      /**
       * The first image pixel found unmappable, `[x, y]`.
       *
       * @minItems 2
       * @maxItems 2
       */
      pixel: [number, number];
      reason: "outside_domain";
    }
  | {
      /**
       * The image pixel nearest the first fold found, `[x, y]`.
       *
       * @minItems 2
       * @maxItems 2
       */
      pixel: [number, number];
      reason: "folds";
    }
  | {
      /**
       * Why.
       */
      message: string;
      reason: "invalid";
    };
/**
 * What a check examines; [`assess`] describes each check.
 */
export type CheckKind =
  | "observability"
  | "convergence"
  | "variance_factor"
  | "projection_sigma"
  | "feature_coverage"
  | "view_outliers"
  | "parameter_correlation"
  | "covariance_linearity"
  | "parameter_conditioning";
/**
 * The calibration-rs workflow a dataset was solved with.
 */
export type Workflow =
  | "single_cam_handeye"
  | "rig_handeye"
  | "rig_handeye_laserline"
  | "laserline_device"
  | "planar_intrinsics"
  | "rig_extrinsics"
  | "rig_laserline_device";

/**
 * The runs kept under a folder, and the folders that hold a run this etendue cannot read.
 */
export interface KeptRuns {
  /**
   * By name.
   */
  runs: StoredRun[];
  /**
   * By name: each folder with a run config that did not read, and why.
   */
  unreadable: UnreadableRun[];
}
/**
 * A kept run, read back.
 */
export interface StoredRun {
  config: RunConfig;
  /**
   * Its folder's name.
   */
  name: string;
  run: Run;
}
/**
 * What a kept run calibrated, and how.
 */
export interface RunConfig {
  /**
   * For a real run calibrated with changes to calibration-rs's default configuration of its
   * workflow (`etendue real calibrate --config`, P24d): the changes, calibration-rs's keys.
   */
  config?: {
    [k: string]: unknown;
  };
  /**
   * The dataset directory, as given (a real dataset's, or its twin's: the manifest's folder).
   */
  dataset: string;
  /**
   * For a real run calibrated from a device spec's initial values (`etendue real calibrate
   * --device-spec`, P24d): the spec's copy in the run folder, its name there
   * ([`RUN_DEVICE_SPEC`]); [`RunConfig::device_spec_path`] finds it.
   */
  device_spec?: string | null;
  /**
   * For a real run read from calibration-rs's export instead of calibrated
   * ([`crate::real::import`], P20e): the export's path, as given.
   */
  export?: string | null;
  options: RunOptions;
  /**
   * The real dataset calibrated (P20a), or twinned: its manifest, and the id that named it.
   */
  real?: DatasetSource | null;
  /**
   * For a real run's twin (P20b): the real run's folder, as given. The twin's ground truth is
   * `gt.json` in its own run folder.
   */
  twin?: string | null;
  version: number;
}
/**
 * How a synthetic dataset was calibrated (the defaults for a real one).
 */
export interface RunOptions {
  /**
   * Calibrate this camera of a rig alone.
   */
  camera?: string | null;
  /**
   * The cover the calibration models over the target; `None` for the automatic choice (the
   * dataset's cover, stated, where its workflow has one).
   */
  coverModel?: CoverModel | null;
  /**
   * Calibrate `etendue detect`'s observations (`features.json`, `laser_features.json`)
   * instead of the ground truth's.
   */
  detected?: boolean;
  /**
   * A ring grid's distortion-aware second pass (calibration-rs's
   * `detector.ringgrid.distortion_aware`): detect each calibrated camera's images again
   * through the lens the procedure gave, and run the procedure again on those detections.
   * Detected observations only. A procedure's own `distortion_aware` asks for it too.
   */
  distortionAware?: boolean;
  noise?: ObservationNoise;
  /**
   * The procedure to run, by value (so a kept run says exactly what ran); `None` for `auto`.
   */
  procedure?: RunProcedure | null;
  /**
   * Trials, with seeds `seed, seed + 1, …` (at least one).
   */
  trials?: number;
}
/**
 * Noise on the analytic observations (`seed` is the first trial's).
 */
export interface ObservationNoise {
  /**
   * Share of seen target points the detector misses, in `[0, 1]`.
   */
  dropout_fraction?: number;
  /**
   * Laser-stripe pixel noise, per axis (px).
   */
  laser_sigma_px?: number;
  /**
   * Share of seen target points that are outliers, in `[0, 1]`.
   */
  outlier_fraction?: number;
  /**
   * An outlier's displacement, per axis (px).
   */
  outlier_sigma_px?: number;
  /**
   * Target-point pixel noise, per axis (px).
   */
  pixel_sigma_px?: number;
  /**
   * The robot's reported TCP rotation error, per rotation-vector component (rad).
   */
  robot_rot_sigma_rad?: number;
  /**
   * The robot's reported TCP translation error, per axis (m).
   */
  robot_trans_sigma_m?: number;
  /**
   * The stream's seed.
   */
  seed?: number;
}
/**
 * A procedure as a run keeps it: its id and its stages.
 */
export interface RunProcedure {
  id: string;
  procedure: ProcedurePart;
}
/**
 * A calibration procedure: stages in order. The last stage's result is the procedure's.
 */
export interface ProcedurePart {
  /**
   * A ring grid's distortion-aware second pass (calibration-rs's
   * `detector.ringgrid.distortion_aware`): run the stages on the plain detections, detect
   * each calibrated camera's images again through the lens they gave, and run the stages
   * again on those detections. Absent (the default): one pass. Detected observations only.
   */
  distortion_aware?: boolean;
  /**
   * The stages, run in order.
   */
  stages: Stage[];
}
/**
 * One stage of a procedure.
 */
export interface Stage {
  /**
   * The camera a single-camera stage calibrates, by scene id; absent, the dataset's only
   * camera (a stage per camera repeats with each id). Rig stages take every camera.
   */
  camera?: string | null;
  free?: Freedoms;
  /**
   * Its id, unique in the procedure; later stages seed from it by this id.
   */
  id: string;
  /**
   * The camera model and its fixed parameters.
   */
  model?: CameraChoice | null;
  /**
   * The workflow.
   */
  problem:
    | "planar_intrinsics"
    | "rig_extrinsics"
    | "single_cam_handeye"
    | "rig_handeye"
    | "laserline_device"
    | "rig_handeye_laserline";
  seed?: Seeds;
  /**
   * How it solves.
   */
  solver?: SolverChoice | null;
}
/**
 * Further estimates freed or held.
 */
export interface Freedoms {
  /**
   * Hold the hand-eye in the joint laser solve (`rig_handeye_laserline`).
   */
  fix_handeye?: boolean | null;
  /**
   * Hold the laser plane (`laserline_device`).
   */
  fix_plane?: boolean | null;
  /**
   * The target poses (view indices) held at their linear estimate (`planar_intrinsics`,
   * `laserline_device`).
   */
  fix_poses?: number[] | null;
  /**
   * Hold the target's pose in the joint laser solve (`rig_handeye_laserline`).
   */
  fix_target?: boolean | null;
  /**
   * The least robot rotation between views the linear hand-eye uses, degrees.
   */
  min_motion_angle_deg?: number | null;
  /**
   * Refine the intrinsics jointly with the rig and the hand-eye (rig workflows).
   */
  refine_intrinsics?: boolean | null;
  /**
   * Refine the cameras' poses in the rig during the hand-eye solve (`rig_handeye`).
   */
  refine_rig?: boolean | null;
  /**
   * Refine each view's robot pose under a prior (hand-eye workflows).
   */
  refine_robot_poses?: boolean | null;
  /**
   * Refine a Scheimpflug sensor's tilt jointly with the rig (rig workflows).
   */
  refine_sensor?: boolean | null;
  /**
   * The robot-pose prior's rotation σ, radians.
   */
  robot_rot_sigma_rad?: number | null;
  /**
   * The robot-pose prior's translation σ, metres.
   */
  robot_trans_sigma_m?: number | null;
}
/**
 * The camera model of a stage and what of it stays fixed.
 */
export interface CameraChoice {
  fix?: FixLists;
  /**
   * The sensor model.
   */
  sensor?: "design" | "identity" | "scheimpflug";
}
/**
 * Fixed parameters.
 */
export interface FixLists {
  /**
   * `k1`, `k2`, `k3`, `p1`, `p2`.
   */
  distortion?: string[] | null;
  /**
   * `fx`, `fy`, `cx`, `cy`.
   */
  intrinsics?: string[] | null;
  /**
   * `tilt_x`, `tilt_y`.
   */
  sensor?: string[] | null;
}
/**
 * What it starts from.
 */
export interface Seeds {
  /**
   * The hand-eye transform.
   */
  handeye?: Seed | null;
  /**
   * Focal lengths and principal points (and with them the distortion).
   */
  intrinsics?: Seed | null;
  /**
   * The laser planes, one per camera in its frame (laser workflows): the design's (nominal or
   * truth: in a simulation the design is the truth) or an earlier stage's estimate.
   */
  planes?: Seed | null;
  /**
   * The cameras' poses in the rig: from an earlier rig stage only (calibration-rs takes the
   * target's pose per view with them). A `rig_handeye_laserline` stage takes a `rig_handeye`
   * stage's whole result here (its cameras, rig and hand-eye) as the joint solve's start.
   */
  rig?: Seed | null;
  /**
   * Scheimpflug tilts.
   */
  sensor?: Seed | null;
}
/**
 * How a stage solves. Absent fields keep the workflow's defaults.
 */
export interface SolverChoice {
  /**
   * Iteration limit of the non-linear solve.
   */
  max_iters?: number | null;
  /**
   * The robust loss on the reprojection residuals.
   */
  robust_loss?: Loss | null;
}
/**
 * A real dataset: its manifest (calibration-rs's `dataset.toml`), and the id that named it.
 */
export interface DatasetSource {
  /**
   * The id it was named by, if any (a private dataset is known by it alone in anything
   * committed).
   */
  id?: string | null;
  /**
   * The manifest's path.
   */
  manifest: string;
}
/**
 * What [`run_dir`] found: every trial's report and, with several, each row's spread.
 */
export interface Run {
  /**
   * With several trials, each estimated parameter's spread ([`param_stats`]).
   */
  param_stats?: ParamStats[] | null;
  reports: Report[];
  row_stats?: RowStats[] | null;
}
/**
 * One estimated parameter over trials, beside its truth and calibration-rs's predicted σ.
 */
export interface ParamStats {
  /**
   * `mean − truth`.
   */
  bias: number;
  /**
   * `cam_left fx`, `hand-eye tx`, …
   */
  label: string;
  mean: number;
  /**
   * calibration-rs's σ for it, the mean over the trials that have one.
   */
  predicted_sigma?: number | null;
  /**
   * Root mean square of `value − truth`.
   */
  rmse: number;
  /**
   * Sample standard deviation over the trials.
   */
  std: number;
  /**
   * Trials it was estimated in.
   */
  trials: number;
  truth: number;
  /**
   * `px`, `deg`, `mm`, or empty (distortion coefficients).
   */
  unit: string;
}
/**
 * A calibration and its comparison with the truth.
 */
export interface Report {
  /**
   * The calibrated cameras.
   */
  cameras: string[];
  estimate: Estimate;
  /**
   * A distortion-aware calibration's first pass (`etendue calibrate --distortion-aware`, a
   * procedure's `distortion_aware`): the first calibration, from the plain detections, and
   * which cameras the result detected again through the lens it gave.
   */
  first_pass?: FirstPassSummary | null;
  /**
   * `"G5.1"`, or `"G5.3"` with lasers; empty without a truth (a real dataset).
   */
  gate: string;
  /**
   * Whether the gate applies (exact analytic observations).
   */
  gated: boolean;
  laser_pixels: number;
  noise?: ObservationNoise | null;
  /**
   * Whether every gated row is within its limit.
   */
  pass: boolean;
  points: number;
  /**
   * The procedure that ran (ADR 0011): a built-in's id (`auto_rig`, …) or a library item's.
   */
  procedure?: string;
  /**
   * calibration-rs's quality verdict on the estimate (`analysis::quality`).
   */
  quality?: QualityReport | null;
  /**
   * A real dataset's calibration (P20a), which has no truth: then there are no rows and no
   * offsets, `gate` is empty and nothing is gated.
   */
  real?: RealSummary | null;
  residuals: Residuals;
  rows: Row[];
  /**
   * What each stage gave, in order (the last is the report's own).
   */
  stages?: StageSummary[];
  /**
   * calibration-rs's predicted uncertainty of the estimate.
   */
  uncertainty?: Predicted | null;
  version: number;
  /**
   * Views given to the solver, target points, laser pixels.
   */
  views: number;
  workflow: Workflow;
}
/**
 * What the calibration found, for drawing beside the truth.
 */
export interface Estimate {
  /**
   * Per calibrated camera: `[fx, fy, cx, cy]`, `[k1, k2, k3, p1, p2]`, `[tilt_x, tilt_y]`.
   */
  cameras: EstimatedCamera[];
  /**
   * The hand-eye transform the workflow solves (`gripper_se3_camera`/`_rig` eye-in-hand,
   * `camera_se3_base`/`rig_se3_base` eye-to-hand), its rig frame the reference camera's.
   */
  handeye?: Iso3Schema | null;
  /**
   * Laser planes in each camera's frame, `n·p + d = 0`.
   */
  laser_planes: (Plane | null)[];
  /**
   * The estimate in the truth's frames, to draw beside it; `None` without a hand-eye or a
   * target pose.
   */
  offsets?: Offsets | null;
}
export interface EstimatedCamera {
  cam_se3_ref: Iso3Schema;
  /**
   * @minItems 5
   * @maxItems 5
   */
  distortion: [number, number, number, number, number];
  id: string;
  /**
   * @minItems 4
   * @maxItems 4
   */
  intrinsics: [number, number, number, number];
  /**
   * @minItems 2
   * @maxItems 2
   */
  tilt: [number, number];
}
/**
 * `cam_se3_ref`: the camera from the reference camera (identity for it).
 */
export interface Iso3Schema {
  /**
   * Unit quaternion `[qx, qy, qz, qw]` (i, j, k, w order).
   *
   * @minItems 4
   * @maxItems 4
   */
  rotation: [number, number, number, number];
  /**
   * Translation `[tx, ty, tz]` in meters.
   *
   * @minItems 3
   * @maxItems 3
   */
  translation: [number, number, number];
}
export interface Plane {
  distance: number;
  /**
   * @minItems 3
   * @maxItems 3
   */
  normal: [number, number, number];
}
/**
 * Where the estimate is relative to the truth. A drawing places each true frame where the
 * scene has it and the estimate at that frame times its offset, at any robot pose.
 */
export interface Offsets {
  /**
   * Per calibrated camera: the estimated camera in the true camera's frame
   * (`true_se3_estimate`, projection frames), through the hand-eye and the rig.
   */
  cameras: Iso3Schema[];
  /**
   * Per calibrated camera, its laser plane: true, then estimated, both in the true camera's
   * frame with unit normals pointing the same way.
   */
  planes: ([Plane, Plane] | null)[];
  target: Iso3Schema;
}
/**
 * A distortion-aware run's first calibration, and which cameras the result detected through it.
 */
export interface FirstPassSummary {
  /**
   * Each camera, in the manifest's order.
   */
  cameras: FirstPassCamera[];
  /**
   * Why the second calibration failed, when it did: the result is then the first calibration,
   * from every camera's plain detections.
   */
  second_pass_error?: string | null;
}
/**
 * One camera of a [`FirstPassSummary`].
 */
export interface FirstPassCamera {
  /**
   * The camera, by id.
   */
  camera: string;
  /**
   * Why the camera kept its plain detections; `None` when it was re-detected through `lens`.
   */
  fallback?: LensFallback | null;
  /**
   * Its features in the first calibration.
   */
  features: number;
  lens: CameraParams;
  /**
   * Their root-mean-square reprojection error (px); `None` without residuals.
   */
  rms_px?: number | null;
  /**
   * Whether the result's detections of this camera went through `lens`: re-detected, and the
   * second calibration is the result.
   */
  through_lens: boolean;
}
/**
 * The camera the first calibration gave (calibration-rs's `CameraParams`): the lens its images
 * were re-detected through.
 */
export interface CameraParams {
  /**
   * Distortion model parameters.
   */
  distortion:
    | {
        type: "none";
      }
    | {
        /**
         * Maximum Newton iterations of [`DistortionModel::undistort`] (0 → 20).
         */
        iters: number;
        /**
         * Radial coefficient k1.
         */
        k1: number;
        /**
         * Radial coefficient k2.
         */
        k2: number;
        /**
         * Radial coefficient k3.
         */
        k3: number;
        /**
         * Tangential coefficient p1.
         */
        p1: number;
        /**
         * Tangential coefficient p2.
         */
        p2: number;
        type: "brown_conrady5";
      }
    | {
        /**
         * Maximum Newton iterations of [`DistortionModel::undistort`] (0 → 20).
         */
        iters: number;
        /**
         * Numerator radial coefficient k1.
         */
        k1: number;
        /**
         * Numerator radial coefficient k2.
         */
        k2: number;
        /**
         * Numerator radial coefficient k3.
         */
        k3: number;
        /**
         * Denominator radial coefficient k4.
         */
        k4: number;
        /**
         * Denominator radial coefficient k5.
         */
        k5: number;
        /**
         * Denominator radial coefficient k6.
         */
        k6: number;
        /**
         * Tangential coefficient p1.
         */
        p1: number;
        /**
         * Tangential coefficient p2.
         */
        p2: number;
        type: "rational";
      }
    | {
        /**
         * Maximum Newton iterations of [`DistortionModel::undistort`] (0 → 20).
         */
        iters: number;
        /**
         * Radial coefficient k1.
         */
        k1: number;
        /**
         * Radial coefficient k2.
         */
        k2: number;
        /**
         * Radial coefficient k3.
         */
        k3: number;
        /**
         * Tangential coefficient p1.
         */
        p1: number;
        /**
         * Tangential coefficient p2.
         */
        p2: number;
        /**
         * Thin-prism coefficient s1 (x correction, r²).
         */
        s1: number;
        /**
         * Thin-prism coefficient s2 (x correction, r⁴).
         */
        s2: number;
        /**
         * Thin-prism coefficient s3 (y correction, r²).
         */
        s3: number;
        /**
         * Thin-prism coefficient s4 (y correction, r⁴).
         */
        s4: number;
        type: "thin_prism";
      }
    | {
        /**
         * Division distortion coefficient.
         */
        lambda: number;
        type: "division";
      }
    | {
        /**
         * Maximum Newton iterations of [`DistortionModel::undistort`] (0 → 20).
         */
        iters: number;
        /**
         * Coefficient of `r²`.
         */
        k1: number;
        /**
         * Coefficient of `r⁴`.
         */
        k2: number;
        /**
         * Coefficient of `r⁶`.
         */
        k3: number;
        /**
         * Coefficient of `r⁸`.
         */
        k4: number;
        type: "kannala_brandt4";
      };
  intrinsics: FxFyCxCy;
  /**
   * Projection model parameters.
   */
  projection:
    | {
        type: "pinhole";
      }
    | {
        type: "equidistant";
      };
  /**
   * Sensor model parameters.
   */
  sensor:
    | {
        type: "identity";
      }
    | {
        /**
         * Row-major homography matrix mapping normalized to sensor coordinates.
         *
         * @minItems 3
         * @maxItems 3
         */
        h: [[number, number, number], [number, number, number], [number, number, number]];
        type: "homography";
      }
    | {
        /**
         * Tilt around X axis in radians. OpenCV's spelling of the tilt
         * parameters, `tau_x`, is accepted on input.
         */
        tilt_x: number;
        /**
         * Tilt around Y axis in radians. OpenCV's spelling of the tilt
         * parameters, `tau_y`, is accepted on input.
         */
        tilt_y: number;
        type: "scheimpflug";
      };
}
/**
 * Pinhole intrinsics (`fx, fy, cx, cy` in pixels).
 */
export interface FxFyCxCy {
  /**
   * Principal point X coordinate in pixels.
   */
  cx: number;
  /**
   * Principal point Y coordinate in pixels.
   */
  cy: number;
  /**
   * Focal length in pixels along X.
   */
  fx: number;
  /**
   * Focal length in pixels along Y.
   */
  fy: number;
}
/**
 * The verdict on a calibration result and the checks behind it.
 */
export interface QualityReport {
  /**
   * Every check, the result-wide ones first, then each camera's.
   */
  checks: QualityCheck[];
  /**
   * The worst verdict of the assessed checks; `warn` when no check could
   * be assessed, since then nothing vouches for the result.
   */
  verdict: "pass" | "warn" | "fail";
}
/**
 * One check of a [`QualityReport`].
 */
export interface QualityCheck {
  /**
   * The camera, for a check made per camera; `None` for one about the
   * whole result.
   */
  camera?: number | null;
  /**
   * What a check examines; [`assess`] describes each check.
   */
  kind:
    | "observability"
    | "convergence"
    | "variance_factor"
    | "projection_sigma"
    | "feature_coverage"
    | "view_outliers"
    | "parameter_correlation"
    | "covariance_linearity"
    | "parameter_conditioning";
  /**
   * The measured value; absent for a check not applicable, and for the
   * observability and convergence checks, which read a status.
   */
  measurement?: Measurement | null;
  /**
   * One sentence on the outcome, or on why the check was not applicable.
   */
  message: string;
  /**
   * Its outcome.
   */
  status: "pass" | "warn" | "fail" | "not_applicable";
  /**
   * What the check names: unobservable or at-bound parameter labels,
   * correlated parameter pairs (`fx/cx`), or outlier views (`view 3`).
   */
  subjects?: string[];
}
/**
 * A check's measured value and the limit that decided its status.
 */
export interface Measurement {
  /**
   * The limit it was compared to: the one it crossed, or, for a pass, the
   * nearest one.
   */
  threshold: number;
  /**
   * The unit of both.
   */
  unit: "pixel" | "fraction" | "ratio" | "sigma" | "correlation";
  /**
   * The measured value; for a check over several items (views, parameter
   * pairs), the worst one.
   */
  value: number;
}
/**
 * What a real dataset's calibration has that a synthetic one's does not: the manifest's view
 * counts, the views left out, and residuals per view.
 */
export interface RealSummary {
  /**
   * The calibration-rs release whose detections the run holds ([`CALIBRATION_RS`] when this
   * etendue made it): its detection cache is keyed by it, so another release cannot read it.
   * `real calibrate`'s release detected and calibrated the dataset; `real import`'s only
   * detected it, the calibration came from elsewhere. `None` in a run kept before etendue
   * recorded it (calibration-rs 1.1.0 and earlier).
   */
  calibration_rs?: string | null;
  /**
   * A distortion-aware run's first pass (`detector.ringgrid.distortion_aware`): which cameras
   * the result detected through their first calibration's lens, which kept their plain
   * detections and why, and a second calibration that failed.
   */
  first_pass?: FirstPassSummary | null;
  /**
   * A laser workflow's stripe residuals, per camera with laser pixels.
   */
  lasers?: LaserResiduals[];
  /**
   * Each detection the runner left out, with its reason.
   */
  rejected: RejectedView[];
  /**
   * The manifest's topology (calibration-rs's `snake_case` name).
   */
  topology: string;
  /**
   * Views the manifest's images formed before screening.
   */
  total_views: number;
  /**
   * Views that entered the calibration.
   */
  usable_views: number;
  /**
   * Residuals of each calibrated view and camera, by view then camera.
   */
  views: ViewResiduals[];
}
/**
 * The laser residuals of one camera.
 */
export interface LaserResiduals {
  /**
   * The camera, by id.
   */
  camera: string;
  /**
   * Largest distance from the line (px).
   */
  max_px: number;
  /**
   * Laser pixels with a residual.
   */
  pixels: number;
  /**
   * Root mean square of the back-projected pixels' distances from the calibrated plane (m).
   */
  rms_m: number;
  /**
   * Root mean square of the pixels' distances from the calibrated laser line in the image
   * (px): the residual the laser solve minimises.
   */
  rms_px: number;
  /**
   * Views with laser pixels.
   */
  views: number;
}
/**
 * A detection the dataset runner left out of the calibration.
 */
export interface RejectedView {
  /**
   * The camera, by id.
   */
  camera: string;
  /**
   * The image, relative to the manifest's folder when it is under it.
   */
  image: string;
  /**
   * calibration-rs's reason.
   */
  reason: string;
}
/**
 * The reprojection residuals of one camera in one calibrated view.
 */
export interface ViewResiduals {
  /**
   * The camera, by id.
   */
  camera: string;
  /**
   * Points with a residual.
   */
  count: number;
  /**
   * Largest Euclidean error (px).
   */
  max_px: number;
  /**
   * Mean Euclidean error (px).
   */
  mean_px: number;
  /**
   * Root mean square per image axis (px).
   */
  rms_axis_px: number;
  /**
   * calibration-rs's view index (the usable views, in pairing order).
   */
  view: number;
}
/**
 * Reprojection residuals of the target points.
 */
export interface Residuals {
  /**
   * Points with a residual.
   */
  count: number;
  /**
   * Every point's Euclidean error (px), view-major.
   */
  errors_px: number[];
  /**
   * Every point's residual with where it is (the first trial's only, in a run of several).
   */
  features?: FeatureResidual[];
  /**
   * Largest Euclidean error (px).
   */
  max_px: number;
  /**
   * calibration-rs's mean Euclidean error (px).
   */
  mean_px: number;
  /**
   * Mean Euclidean error per camera (px), in the ground truth's camera order.
   */
  per_camera_mean_px: number[];
  /**
   * Root mean square per image axis (px): `√(Σ(du² + dv²) / 2n)`.
   */
  rms_axis_px: number;
}
/**
 * One target point's reprojection residual.
 */
export interface FeatureResidual {
  /**
   * The camera, by id.
   */
  camera: string;
  /**
   * The capture, by id (a real dataset's: calibration-rs's view index).
   */
  capture: string;
  /**
   * The observed pixel.
   *
   * @minItems 2
   * @maxItems 2
   */
  observed_px: [number, number];
  /**
   * The target point, by its index in the ground truth's target (a real dataset's: the
   * feature's index in its view).
   */
  point: number;
  /**
   * The pixel the estimate projects it to.
   *
   * @minItems 2
   * @maxItems 2
   */
  projected_px: [number, number];
}
/**
 * One compared quantity: its error, and the gate's limit if it has one.
 */
export interface Row {
  label: string;
  limit?: number | null;
  value: number;
}
/**
 * One stage of a procedure's run.
 */
export interface StageSummary {
  cameras: string[];
  id: string;
  mean_reproj_px: number;
  points: number;
  views: number;
  workflow: Workflow;
}
/**
 * calibration-rs's predicted uncertainty of the estimate (its covariance's diagonal).
 */
export interface Predicted {
  /**
   * The parameters held fixed (the σ are conditional on them).
   */
  fixed: string[];
  /**
   * calibration-rs's parameter labels (`cam0.fx`, `gripper_se3_rig.tx`, …), `camN` being the
   * report's `cameras[N]`.
   */
  labels: string[];
  /**
   * The reprojection noise σ the residuals imply (px).
   */
  noise_px?: number | null;
  /**
   * The σ of each, in calibration-rs's units (px, radians, metres).
   */
  sigma: number[];
}
/**
 * Statistics of a row over trials.
 */
export interface RowStats {
  label: string;
  limit?: number | null;
  max: number;
  mean: number;
  std: number;
}
/**
 * A kept run that does not read: a newer etendue's, or damaged.
 */
export interface UnreadableRun {
  /**
   * Its folder's name.
   */
  name: string;
  reason: string;
}
