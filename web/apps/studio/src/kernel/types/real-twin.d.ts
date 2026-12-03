/**
 * DO NOT EDIT: generated from schemas/*.schema.json by `bun run generate:types` (in web/).
 * The source of truth is the Rust types (`etendue-scene`, `etendue-cli::calibrate`).
 */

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
 * A real run against its twin.
 */
export interface TwinReport {
  /**
   * The cameras, by id.
   */
  cameras: string[];
  /**
   * The dataset: its id, or its manifest's path.
   */
  dataset: string;
  /**
   * The real estimate, parameter by parameter.
   */
  estimate: Estimated[];
  /**
   * Each camera's mean residual over the image, real and twin.
   */
  maps: ResidualMap[];
  noise: ObservationNoise;
  real: Calibration;
  /**
   * The detections the dataset runner left out.
   */
  rejected: RejectedView[];
  /**
   * The manifest's topology (calibration-rs's `snake_case` name).
   */
  topology: string;
  total_views: number;
  /**
   * The twin's trials.
   */
  trials: number;
  twin: Calibration;
  /**
   * Views that entered the real calibration, and the views the manifest's images formed.
   */
  usable_views: number;
  version: number;
  versus: Versus;
  /**
   * calibration-rs's view scatter of the real run: how many times its parameters vary across
   * views more than its residual noise predicts (its σ is scaled by it); `None` when they agree.
   */
  view_scatter?: number | null;
  /**
   * Each view's residuals, real and twin.
   */
  views: ViewVersus[];
  workflow: Workflow;
}
/**
 * One parameter of the real estimate, labelled as [`calibrate::ParamStats`] labels it.
 */
export interface Estimated {
  label: string;
  /**
   * calibration-rs's σ; `None` for a parameter it held fixed.
   */
  sigma?: number | null;
  /**
   * `px`, `deg`, `mm`, or empty.
   */
  unit: string;
  /**
   * The value; `None` for a hand-eye component, which is measured as an offset in
   * calibration-rs's tangent and has no value of its own.
   */
  value?: number | null;
}
/**
 * One camera's mean residual (projected − observed) over a grid on its image.
 */
export interface ResidualMap {
  camera: string;
  /**
   * Bins across and down the image (the grid the whiteness across the image is scored on).
   *
   * @minItems 2
   * @maxItems 2
   */
  grid: [number, number];
  /**
   * The real run's bins, row-major from the top left.
   */
  real: MapBin[];
  /**
   * The image's width and height (px).
   *
   * @minItems 2
   * @maxItems 2
   */
  size: [number, number];
  /**
   * The twin's first trial's bins.
   */
  twin: MapBin[];
}
/**
 * The residuals in one bin of a [`ResidualMap`].
 */
export interface MapBin {
  /**
   * The mean residual (px); zero in a bin without points.
   */
  du_px: number;
  dv_px: number;
  points: number;
}
/**
 * The noise the twin's observations got (the level the real run implies), with the first
 * trial's seed.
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
 * The real calibration.
 */
export interface Calibration {
  /**
   * Largest Euclidean error (px).
   */
  max_px: number;
  /**
   * calibration-rs's mean Euclidean error (px).
   */
  mean_px: number;
  /**
   * The reprojection noise σ calibration-rs infers from the residuals (px).
   */
  noise_px?: number | null;
  /**
   * Points with a residual.
   */
  points: number;
  /**
   * calibration-rs's quality verdict.
   */
  quality?: QualityReport | null;
  /**
   * Root mean square per image axis (px).
   */
  rms_axis_px: number;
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
   * What the check examines.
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
 * Each camera's residuals and each parameter the twin's trials move, real against twin.
 */
export interface Versus {
  cameras: CameraVersus[];
  params: ParamVersus[];
}
/**
 * One camera, real against twin.
 */
export interface CameraVersus {
  camera: string;
  /**
   * The stripe residuals, for a camera with laser pixels in both.
   */
  laser?: LaserVersus | null;
  real: Whiteness;
  /**
   * `real.rms_axis_px / twin.rms_axis_px` (`null` when the twin has no residual).
   */
  rms_ratio?: number | null;
  twin: Whiteness;
}
/**
 * One camera's laser stripe residuals, real against twin.
 */
export interface LaserVersus {
  real: LaserResiduals;
  /**
   * `real.rms_px / twin.rms_px`: the line distance, the residual the laser solve minimises.
   */
  rms_ratio?: number | null;
  twin: LaserResiduals;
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
 * The residuals of one camera of one calibration. A score without a bin to score is NaN, which
 * JSON writes as `null`.
 */
export interface Whiteness {
  /**
   * The largest bin's mean residual (px).
   */
  max_bin_px: number;
  /**
   * Points with a residual.
   */
  points: number;
  /**
   * The mean radial residual (px, positive outward) in each ring, centre outward (`null` for
   * a ring without points).
   *
   * @minItems 4
   * @maxItems 4
   */
  radial_px: [number | null, number | null, number | null, number | null];
  /**
   * Root mean square per image axis (px).
   */
  rms_axis_px: number;
  /**
   * Across the image: `Σ n |mean|² / σ²` over the bins, per degree of freedom (1 when white).
   */
  spatial?: number | null;
  /**
   * Within each view: as `spatial`, on each view's own coarser grid (1 when white).
   */
  view?: number | null;
}
/**
 * One parameter, real against twin.
 */
export interface ParamVersus {
  /**
   * `(real − twin mean) / twin std`: how far the real estimate is from where its twin
   * lands, in the twin's σ.
   */
  distance_sigma: number;
  /**
   * As [`crate::calibrate::ParamStats`] labels it (`cam0 fx`, `hand-eye tz`).
   */
  label: string;
  /**
   * The real estimate (the twin's truth).
   */
  real: number;
  /**
   * calibration-rs's σ of the real estimate.
   */
  real_sigma?: number | null;
  /**
   * calibration-rs's σ of the twin's, the mean over its trials.
   */
  twin_sigma?: number | null;
  /**
   * The twin's standard deviation over its trials.
   */
  twin_std: number;
  unit: string;
}
/**
 * One view's residuals in one camera, real and twin.
 */
export interface ViewVersus {
  camera: string;
  real?: ViewStat | null;
  twin?: ViewStat | null;
  /**
   * calibration-rs's view index (the usable views in pairing order); the twin's views are the
   * same, in the same order.
   */
  view: number;
}
/**
 * The residuals of one view in one camera.
 */
export interface ViewStat {
  /**
   * Largest Euclidean error (px).
   */
  max_px: number;
  /**
   * Mean Euclidean error (px).
   */
  mean_px: number;
  points: number;
  /**
   * Root mean square per image axis (px).
   */
  rms_axis_px: number;
}
