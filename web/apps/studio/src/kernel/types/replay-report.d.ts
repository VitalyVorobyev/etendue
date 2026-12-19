/**
 * DO NOT EDIT: generated from schemas/*.schema.json by `bun run generate:types` (in web/).
 * The source of truth is the Rust types (`etendue-scene`, `etendue-cli::calibrate`).
 */

/**
 * Whether an exposure was clamped to its range.
 */
export type Clamp = "min" | "max";
/**
 * Where a laser line projected on a covered target scatters (calibration-rs's `laser_scatter`,
 * with its names).
 */
export type LaserScatter = "cover_top" | "pattern";
/**
 * How a calibration models a cover over the target (`--cover-model`).
 *
 * Where it is optional, `None` is the automatic choice: [`CoverModel::Stated`] when the dataset
 * (or a replay's cell) has a cover, [`CoverModel::None`] when it has none.
 */
export type CoverModel = "none" | "stated" | "estimate";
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
 * `replay_report.json`.
 */
export interface ReplayReport {
  /**
   * The replay's blur and detections against the real run's (gate G25.5), when the real run
   * measured its blur: read against the replay's truth, whether or not its calibration
   * succeeded.
   */
  blur?: BlurComparison | null;
  /**
   * The replay's calibration against its truth; `None` when it failed.
   */
  calibration?: ReplayCalibration | null;
  /**
   * Why the replay's calibration failed (calibration-rs's error).
   */
  calibration_error?: string | null;
  cameras: ReplayCamera[];
  cell: PhotometricCell;
  /**
   * Gate G24.4's check; `None` with a cover or sensor noise, or without a calibration.
   */
  closure?: Closure | null;
  cover: CoverReport;
  /**
   * The real dataset's id, or its manifest's file name.
   */
  dataset: string;
  /**
   * The replay calibration's first pass when it was distortion-aware (the run's
   * `detector.ringgrid.distortion_aware`): which cameras it detected through their first
   * calibration's lens (their detections above are those), which kept their plain detections
   * and why.
   */
  first_pass?: FirstPassSummary | null;
  /**
   * The focus distance the cameras' optics take, metres, and whether it is the cell's
   * (otherwise the median target depth plus the image distance).
   */
  focus_distance_m: number;
  focus_from_cell: boolean;
  /**
   * What the replay could not do as the real run did.
   */
  notes?: string[];
  real: ResidualStats;
  /**
   * The real calibration's workflow, and the replay's (a laser workflow is replayed by its
   * target images: rig hand-eye).
   */
  real_workflow:
    | "single_cam_handeye"
    | "rig_handeye"
    | "rig_handeye_laserline"
    | "laserline_device"
    | "planar_intrinsics"
    | "rig_extrinsics"
    | "rig_laserline_device";
  /**
   * The robot poses the views are posed by.
   */
  robot_poses?: "recorded" | "corrected";
  /**
   * The station's geometry (`placement: auto`).
   */
  station?: StationGeometry | null;
  version: number;
  /**
   * The views the real calibration took, each replayed.
   */
  views: number;
  workflow: Workflow;
}
/**
 * A replay's blur against the real run's.
 */
export interface BlurComparison {
  cameras: CameraComparison[];
  /**
   * The f-number both runs' ratios are fitted at (the cell's).
   */
  f_number: number;
  /**
   * Replay views matched to a real view by their robot pose.
   */
  views_matched: number;
}
/**
 * One camera's comparison: each pair is `[real, replay]`.
 */
export interface CameraComparison {
  camera: string;
  /**
   * Features detected.
   *
   * @minItems 2
   * @maxItems 2
   */
  detected: [number, number];
  /**
   * The replay's count over the real one's, minus one.
   */
  detected_change: number;
  /**
   * The detector ratio each run's fit needs at [`BlurComparison::f_number`] (`None` where the
   * run does not determine the camera's defocus).
   *
   * @minItems 2
   * @maxItems 2
   */
  detector_ratio: [number | null, number | null];
  /**
   * The angle between the planes of best focus each run's blur puts free of a lens model
   * (`None` unless both runs determine the camera's defocus).
   */
  free_plane_angle_deg?: number | null;
  /**
   * The correlation of the detection maps (a board point detected or not), pooled over the
   * views: every point the real calibration projects inside the image.
   */
  map_correlation?: number | null;
  /**
   * The detection maps' correlation per view, its least and its median over the views that
   * have one: a view where one run detects nothing and the other something counts as 0 (a
   * view lost), one where either map is otherwise constant (all or nothing in both, or every
   * point in one) has none.
   *
   * @minItems 2
   * @maxItems 2
   */
  map_correlation_per_view?: [number, number] | null;
  /**
   * The views [`CameraComparison::map_correlation_per_view`] is taken over.
   */
  map_views?: number;
  /**
   * Features found with a blur in both, matched by view and board point.
   */
  matched: number;
  matched_mean_px: number;
  /**
   * Over the matched features: the RMS and the mean of replay σ − real σ (px).
   */
  matched_rms_px: number;
  /**
   * The noise law of each, `var = a + b·σ²` per image axis (`[a px², b]`), from those
   * residuals: a straight line through binned variances. `a` is its intercept, not a variance,
   * and is negative where the variance grows faster than linearly in σ² (as a replay's
   * detection error against its truth does: flat at small σ, steeper above).
   *
   * @minItems 2
   * @maxItems 2
   */
  noise_law: [[number, number] | null, [number, number] | null];
  /**
   * The ratio the replay's detector has on its renders: its fitted ratio times its rendering
   * f-number over the cell's.
   */
  replay_render_ratio?: number | null;
  /**
   * The RMS residual of each (px): the real calibration's reprojection residual, the replay's
   * detection error against its truth.
   *
   * @minItems 2
   * @maxItems 2
   */
  residual_rms_px?: [number | null, number | null];
  /**
   * The replay's median over the real one's, minus one.
   */
  sigma_median_change: number;
  /**
   * The median measured σ (px).
   *
   * @minItems 2
   * @maxItems 2
   */
  sigma_median_px: [number, number];
  /**
   * The correlation of the two runs' detection counts across the views (one count per view
   * and run), not of their maps.
   */
  view_count_correlation?: number | null;
  /**
   * Real views with detections where the replay has none.
   */
  views_lost: number;
}
/**
 * The replay's calibration against its truth.
 */
export interface ReplayCalibration {
  cameras: CameraErrors[];
  /**
   * An estimated cover's thickness, metres, and the cell's.
   *
   * @minItems 2
   * @maxItems 2
   */
  cover_thickness_m?: [number, number] | null;
  /**
   * Hand-eye error: degrees, mm (`gripper_se3_rig` eye-in-hand, `rig_se3_base` eye-to-hand).
   *
   * @minItems 2
   * @maxItems 2
   */
  handeye: [number, number];
  /**
   * The hand-eye error (degrees, mm, as `handeye`) with that turn removed from the estimate
   * (a first-order correction): the principal-point-invariant rotation and translation errors
   * the closure judges.
   *
   * @minItems 2
   * @maxItems 2
   */
  handeye_invariant?: [number, number] | null;
  /**
   * Eye-to-hand: the truth's base-to-rig distance, metres, the lever arm of `handeye`'s
   * distance.
   */
  handeye_lever_m?: number | null;
  /**
   * The rig's position error, mm, free of the hand-eye rotation's lever arm: eye-in-hand
   * `gripper_se3_rig`'s translation (`handeye`'s distance), eye-to-hand `base_se3_rig`'s.
   */
  handeye_position_mm: number;
  /**
   * The turn (degrees) the reference camera's principal-point error implies:
   * `|(δcy/fy, −δcx/fx)|`, δc estimate − truth, f the truth's.
   */
  principal_point_rotation_deg?: number | null;
  /**
   * The rig's reference camera, whose frame is the rig's (its `cam_se3_rig` the identity in the
   * truth; a single camera itself). Absent when no camera's frame is the rig's, and in reports
   * written before the closure's rotation was judged on `handeye_invariant`.
   */
  reference_camera?: string | null;
  residuals: ResidualStats;
  /**
   * Target pose error: degrees, mm (as captured only).
   *
   * @minItems 2
   * @maxItems 2
   */
  target?: [number, number] | null;
}
/**
 * One camera's errors (estimate − truth).
 */
export interface CameraErrors {
  camera: string;
  /**
   * `k1, k2, k3, p1, p2` (zero for a model without them).
   *
   * @minItems 5
   * @maxItems 5
   */
  distortion: [number, number, number, number, number];
  /**
   * `cam_se3_rig`: degrees, mm.
   *
   * @minItems 2
   * @maxItems 2
   */
  extrinsics: [number, number];
  /**
   * `fx, fy, cx, cy`, px.
   *
   * @minItems 4
   * @maxItems 4
   */
  intrinsics_px: [number, number, number, number];
  /**
   * Scheimpflug tilt `x, y`, degrees.
   *
   * @minItems 2
   * @maxItems 2
   */
  tilt_deg: [number, number];
}
/**
 * Residual statistics of a calibration.
 */
export interface ResidualStats {
  count: number;
  mean_px: number;
  rms_axis_px: number;
  /**
   * Euclidean RMS, `√(Σ(du² + dv²) / n)`.
   */
  rms_px: number;
}
/**
 * One camera of a replay.
 */
export interface ReplayCamera {
  black_dn: number;
  /**
   * The blur of its images, when the cell blurs them (P25b).
   */
  blur?: ReplayBlur | null;
  camera: string;
  /**
   * Detected features against their true pixels, Euclidean RMS (px).
   */
  detection_rms_px?: number | null;
  exposure: ResolvedExposure;
  features_detected: number;
  features_expected: number;
  michelson: number;
  optics: OpticsSpec;
  saturated_fraction?: number | null;
  /**
   * Mean paper and ink levels about the features, DN, and their Michelson contrast.
   */
  white_dn: number;
}
/**
 * One camera's blur in a replay (P25b).
 */
export interface ReplayBlur {
  /**
   * The detector's σ per model σ the cell gives.
   */
  detector_ratio: number;
  /**
   * The floor, σ in pixels.
   */
  floor_sigma_px: number;
  /**
   * The σ of the blur's Gaussian part, px: diffraction and the floor in quadrature.
   */
  gaussian_sigma_px: number;
  optics: OpticsSpec;
}
/**
 * The optics of the blur: the lens (pupil magnification by its entrance pupil), its focus
 * from the image-plane datum, the sensor's physical tilt.
 */
export interface OpticsSpec {
  /**
   * Distance from the image-plane datum to the plane in focus, metres, as a lens's focus scale
   * reads it.
   */
  focus_distance_m: number;
  lens: LensOptics;
  sensor: SensorOptics;
  /**
   * The sensor's tilt `[τx, τy]` about the image-plane datum, radians, in calibration-rs's
   * (OpenCV's) convention.
   *
   * @minItems 2
   * @maxItems 2
   */
  tilt_rad?: [number, number];
}
/**
 * The lens.
 */
export interface LensOptics {
  /**
   * Signed distance from H to the entrance pupil, metres (positive toward the object).
   */
  entrance_pupil_m?: number;
  /**
   * f-number: the focal length over the entrance pupil diameter.
   */
  f_number: number;
  /**
   * Effective focal length, metres.
   */
  focal_length_m: number;
  /**
   * How the lens focuses.
   */
  focusing?: {
    type: "unit";
  };
  /**
   * What the lens is, e.g. `Kowa LM25HC`.
   */
  name?: string | null;
  /**
   * Signed distance from the rear principal point H′ to the front one H, metres (positive
   * when H lies on the object side).
   */
  principal_gap_m?: number;
}
/**
 * The sensor.
 */
export interface SensorOptics {
  /**
   * What the sensor is, e.g. `Sony IMX174`.
   */
  name?: string | null;
  /**
   * Pixel pitch, metres.
   */
  pixel_pitch_m: number;
}
/**
 * The exposure a camera's run used.
 */
export interface ResolvedExposure {
  /**
   * An automatic exposure clamped to its range; `None` for a fixed one or one within range.
   */
  clamped?: Clamp | null;
  /**
   * Seconds.
   */
  exposure_s: number;
}
/**
 * The cell as given.
 */
export interface PhotometricCell {
  /**
   * Radiance of a uniform white environment around the cell, W/(m²·sr) (0 by default: the
   * table alone lights it).
   */
  ambient_radiance?: number;
  /**
   * How the images are blurred (version 2; absent: sharp images).
   */
  blur?: CellBlur | null;
  /**
   * The exposure: fixed, or automatic per camera.
   */
  exposure:
    | {
        /**
         * Seconds.
         */
        exposure_s: number;
        type: "fixed";
      }
    | {
        /**
         * Share of the full well, in `(0, 1]` ([`DEFAULT_FILL`]).
         */
        fill?: number;
        /**
         * The longest exposure, seconds.
         */
        max_s: number;
        /**
         * The shortest exposure, seconds.
         */
        min_s: number;
        type: "auto";
      };
  /**
   * The lens's transmission, in `(0, 1]` (1 by default).
   */
  lens_transmission?: number;
  optics: CellOptics;
  render?: CellRender;
  /**
   * The sensor: a library file holding one (relative to the cell file), or the sensor itself.
   */
  sensor: string | SensorPart;
  /**
   * The target's surface: its optics and cover, or a library target file whose surface it is
   * (relative to the cell file).
   */
  surface: string | SurfaceSpec;
  table: LightTable;
  /**
   * The target's print (`as_captured` by default: the manifest's).
   */
  target?:
    | "as_captured"
    | (
        | {
            /**
             * Board layout (`kind`-tagged: chessboard, charuco, puzzleboard,
             * ringgrid).
             */
            board:
              | {
                  /**
                   * Number of interior corners across the board (the image's
                   * columns axis when the board is seen as declared).
                   */
                  cols: number;
                  kind: "chessboard";
                  /**
                   * Number of interior corners down the board (the image's rows
                   * axis when the board is seen as declared).
                   */
                  rows: number;
                  /**
                   * Edge length of one square in metres.
                   */
                  square_size_m: number;
                }
              | {
                  /**
                   * Number of squares along the cols axis.
                   */
                  cols: number;
                  /**
                   * ArUco dictionary identifier (e.g. `"DICT_4X4_50"`). The
                   * detector validates this against the supported set.
                   */
                  dictionary: string;
                  kind: "charuco";
                  /**
                   * Edge length of an embedded marker in metres.
                   */
                  marker_size_m: number;
                  /**
                   * Number of squares along the rows axis (full grid, not
                   * interior corners).
                   */
                  rows: number;
                  /**
                   * Edge length of one square in metres.
                   */
                  square_size_m: number;
                }
              | {
                  /**
                   * Edge length of one cell in metres.
                   */
                  cell_size_m: number;
                  kind: "puzzleboard";
                  /**
                   * Board dimensions as `puzzle_<rows>x<cols>` (e.g.
                   * `"puzzle_12x12"`; the `puzzle_` prefix is optional).
                   */
                  layout: string;
                  /**
                   * The column of the master pattern the board's left column of
                   * squares is cut from. Omitted keeps 0, the master's left column;
                   * `origin_col` plus the layout's cols must not exceed 501.
                   */
                  origin_col?: number;
                  /**
                   * The row of the 501 × 501-square master pattern the board's top
                   * row of squares is cut from. Omitted keeps 0, the master's top
                   * row; `origin_row` plus the layout's rows must not exceed 501.
                   *
                   * A board printed from elsewhere on the master pattern decodes to
                   * its own place there and is found only with that place declared.
                   * Its target points are in the board's own frame whatever the
                   * origin: the top-left outer corner of the board is the origin of
                   * the target frame.
                   */
                  origin_row?: number;
                }
              | {
                  /**
                   * How the markers are told apart. Omitted keeps `"coded"`.
                   */
                  coding?:
                    | "coded"
                    | {
                        plain: {
                          /**
                           * The board carries the triad of filled origin dots that the
                           * target generator places near its centre. Defaults to `true`.
                           *
                           * A view is labelled in the board frame whenever all three dots are
                           * in it among detected markers, however small a part of the board
                           * it shows; a view without them, or with only one or two, yields no
                           * features. `false`, a plain board without dots, is not supported:
                           * its views have no board coordinates, and a manifest that sets it
                           * is rejected before detection.
                           */
                          origin_dots?: boolean;
                        };
                      };
                  kind: "ringgrid";
                  /**
                   * The marker lattice. Omitted keeps `"hex"`.
                   */
                  lattice?: "hex" | "rect";
                  /**
                   * Number of columns: on a hexagonal lattice, of the longest
                   * (even-indexed) rows, the shorter rows being derived by the
                   * layout; on a rectangular lattice, of every row.
                   */
                  long_row_cols: number;
                  /**
                   * Inner ring radius in metres.
                   */
                  marker_inner_radius_m: number;
                  /**
                   * Outer ring radius in metres.
                   */
                  marker_outer_radius_m: number;
                  /**
                   * Width of each ring band in metres. Coded markers need it, greater
                   * than zero; plain markers ignore it, so it may be left out for
                   * them.
                   */
                  marker_ring_width_m?: number;
                  /**
                   * Center-to-center spacing between adjacent markers in metres. On a
                   * rectangular lattice it is both the row and the column step.
                   */
                  pitch_m: number;
                  /**
                   * Number of marker rows.
                   */
                  rows: number;
                };
            type: "board";
          }
        | {
            /**
             * The print.
             */
            target:
              | {
                  /**
                   * Inner corner columns.
                   */
                  inner_cols: number;
                  /**
                   * Inner corner rows.
                   */
                  inner_rows: number;
                  /**
                   * White inset in the black squares, as a fraction of the side.
                   */
                  inner_square_rel?: number | null;
                  kind: "chessboard";
                  /**
                   * Square side, mm.
                   */
                  square_size_mm: number;
                }
              | {
                  /**
                   * Marker border width in bits.
                   */
                  border_bits?: number;
                  /**
                   * Square columns.
                   */
                  cols: number;
                  /**
                   * ArUco dictionary, e.g. `"DICT_4X4_50"`.
                   */
                  dictionary: string;
                  /**
                   * White inset in the plain black squares, as a fraction of the side.
                   */
                  inner_square_rel?: number | null;
                  kind: "charuco";
                  /**
                   * Marker placement; `opencv_charuco` (OpenCV's modern layout).
                   */
                  marker_layout?: "opencv_charuco";
                  /**
                   * Marker side as a fraction of the square side.
                   */
                  marker_size_rel: number;
                  /**
                   * Square rows.
                   */
                  rows: number;
                  /**
                   * Square side, mm.
                   */
                  square_size_mm: number;
                }
              | {
                  /**
                   * Circle diameter as a fraction of the square side.
                   */
                  circle_diameter_rel?: number;
                  /**
                   * The three circles.
                   *
                   * @minItems 3
                   * @maxItems 3
                   */
                  circles: [MarkerCircle, MarkerCircle, MarkerCircle];
                  /**
                   * Inner corner columns.
                   */
                  inner_cols: number;
                  /**
                   * Inner corner rows.
                   */
                  inner_rows: number;
                  /**
                   * White inset in the black squares, as a fraction of the side.
                   */
                  inner_square_rel?: number | null;
                  kind: "marker_board";
                  /**
                   * Square side, mm.
                   */
                  square_size_mm: number;
                }
              | {
                  /**
                   * Square columns.
                   */
                  cols: number;
                  /**
                   * Edge-dot diameter as a fraction of the square side.
                   */
                  dot_diameter_rel?: number;
                  kind: "puzzle_board";
                  /**
                   * Master column of the board's first square.
                   */
                  origin_col?: number;
                  /**
                   * Master row of the board's first square.
                   */
                  origin_row?: number;
                  /**
                   * Square rows.
                   */
                  rows: number;
                  /**
                   * Square side, mm.
                   */
                  square_size_mm: number;
                }
              | {
                  /**
                   * Squares along the cylinder axis.
                   */
                  axial_squares: number;
                  /**
                   * Master column the strip is cut from.
                   */
                  axial_start_col?: number;
                  /**
                   * Squares around the circumference: a supported period (12, 18,
                   * 24, 30, 36 or 42).
                   */
                  circumference_squares: number;
                  /**
                   * Edge-dot diameter as a fraction of the square side.
                   */
                  dot_diameter_rel?: number;
                  kind: "puzzlepole";
                  /**
                   * Square side, mm.
                   */
                  square_size_mm: number;
                  /**
                   * Master row the strip is cut from (the seam); must match the
                   * period (see calib-targets `PuzzlePolePeriod`).
                   */
                  start_row: number;
                };
            type: "printed";
          }
        | {
            /**
             * Extent along local Y, in metres.
             */
            height: number;
            type: "rectangle";
            /**
             * Extent along local X, in metres.
             */
            width: number;
          }
      );
  /**
   * Format version: [`CELL_VERSION`], or 1 for a cell without `blur`.
   */
  version: number;
  /**
   * The wavelength the cell is lit at, nanometres.
   */
  wavelength_nm: number;
}
/**
 * How the cell blurs its images (`blur`, cell version 2). Absent: sharp images.
 */
export interface CellBlur {
  /**
   * Per-camera values, by camera id, over the ones above.
   */
  cameras?: {
    [k: string]: CameraBlurOverride;
  };
  /**
   * The ratio of a detector's blur σ to the model's second-moment σ (`k_d`, gate G25.3; 1 by
   * default). The render does not use it: it relates the σ calibration-rs measures on the
   * images to the model's.
   */
  detector_ratio?: number;
  /**
   * Blur the images (true by default). False keeps the section and renders sharp images, as a
   * cell without one does.
   */
  enabled?: boolean;
  /**
   * The f-number of the blur (by default `optics.f_number`).
   */
  f_number?: number | null;
  /**
   * The cameras' blur floor beyond defocus and diffraction, σ in pixels (0 by default).
   */
  floor_sigma_px?: number;
  /**
   * Where the lens is focused. By default `optics.focus_distance_m` from the image plane, or
   * its default.
   */
  focus?: CellFocus | null;
  /**
   * How far beyond the frame the render reaches for the light the blur brings into it, px.
   * Given, it binds: an image whose blur reaches farther is refused. Absent, the default
   * (32 px), or the blur's farthest reach over the views when that is more.
   */
  margin_px?: number | null;
  /**
   * The lens's pupil magnification `m_p`, exit over entrance pupil (1 by default).
   */
  pupil_magnification?: number;
  /**
   * Canonical pixels per camera pixel, and the blur's sub-pixels per side
   * ([`DEFAULT_BLUR_SUPERSAMPLE`] by default).
   */
  supersample?: number;
}
/**
 * One camera's blur values over the cell's.
 */
export interface CameraBlurOverride {
  /**
   * The detector's σ per model σ.
   */
  detector_ratio?: number | null;
  /**
   * The f-number.
   */
  f_number?: number | null;
  /**
   * The blur floor, σ in pixels.
   */
  floor_sigma_px?: number | null;
  /**
   * Where the lens is focused.
   */
  focus?: CellFocus | null;
  /**
   * The lens's pupil magnification.
   */
  pupil_magnification?: number | null;
  /**
   * How far the physical sensor tilt is turned about the optical axis from where the
   * calibrated tilt puts it, degrees ([`turn`]): the plane of best focus turned with it, the
   * projection unchanged. `etendue real blur` fits it; a camera's own only.
   */
  tilt_azimuth_deg?: number | null;
}
/**
 * A focus setting: the distance to the in-focus point on the axis, from a reference.
 */
export interface CellFocus {
  /**
   * Distance, metres.
   */
  distance_m: number;
  /**
   * What it is measured from (`datum` by default: the image plane).
   */
  reference?: "datum" | "front_principal_plane" | "entrance_pupil";
}
/**
 * What the calibration does not give about the lens.
 */
export interface CellOptics {
  /**
   * The f-number.
   */
  f_number: number;
  /**
   * Distance from the image plane to the plane in focus, metres (by default the median
   * distance from the cameras to the target over the views).
   */
  focus_distance_m?: number | null;
  /**
   * The cameras' pixel pitch, metres, when it is not the sensor's.
   */
  pixel_pitch_m?: number | null;
}
/**
 * The render.
 */
export interface CellRender {
  /**
   * The images' bit depth (8 by default).
   */
  bits?: number;
  /**
   * The sensor's temporal noise (shot, dark, read): `on` by default, `off` for a noise-free
   * linear sensor.
   */
  noise?: "on" | "off";
  /**
   * Cycles samples per pixel (256 by default).
   */
  samples?: number;
}
/**
 * The sensor itself.
 */
export interface SensorPart {
  /**
   * Dark current, electrons per pixel per second.
   */
  dark_current_e_per_s?: number | null;
  /**
   * Peak quantum efficiency, in `[0, 1]`.
   */
  peak_qe?: number | null;
  /**
   * Pixel pitch, metres.
   */
  pixel_pitch_m: number;
  /**
   * Quantum efficiency against wavelength, `[[nm, qe], …]` with the wavelengths increasing:
   * the radiometry interpolates it linearly at the laser's wavelength (and holds the end
   * values beyond the ends). Absent, it uses `peak_qe` at every wavelength.
   */
  qe_curve?: [number, number][] | null;
  /**
   * Read noise (RMS), electrons.
   */
  read_noise_e?: number | null;
  /**
   * Active pixels, `[width, height]`.
   *
   * @minItems 2
   * @maxItems 2
   */
  resolution: [number, number];
  /**
   * Full-well capacity, electrons.
   */
  well_depth_e?: number | null;
}
/**
 * The surface itself.
 */
export interface SurfaceSpec {
  /**
   * Diffuse (Lambertian) reflectance of the pattern's dark state at the cell's wavelength,
   * in `[0, 1]` and at most `white_reflectance`.
   */
  black_reflectance: number;
  /**
   * A transparent protective layer over the pattern.
   */
  cover?: CoverSpec | null;
  /**
   * The surface's own front interface (a film, a laminate, glossy ink); absent, the surface
   * is purely diffuse.
   */
  specular?: SpecularSpec | null;
  /**
   * Diffuse (Lambertian) reflectance of the pattern's light state at the cell's wavelength,
   * in `[0, 1]`.
   */
  white_reflectance: number;
}
/**
 * A transparent plane-parallel cover over the pattern.
 */
export interface CoverSpec {
  /**
   * The cover's top surface.
   */
  finish:
    | {
        type: "clear";
      }
    | {
        /**
         * Full width at half maximum of the reflected lobe, radians, in `(0, π)`.
         */
        lobe_fwhm_rad: number;
        type: "anti_glare";
      };
  /**
   * Where a laser line on the target scatters; absent, the finish decides
   * ([`CoverSpec::laser_scatter`]).
   */
  laser_scatter?: LaserScatter | null;
  /**
   * Refractive index, `> 1`; default 1.5 (a typical glass or acrylic).
   */
  refractive_index?: number;
  /**
   * Thickness, metres, `> 0`.
   */
  thickness_m: number;
}
/**
 * A specular interface: Fresnel reflection with a rough lobe.
 */
export interface SpecularSpec {
  /**
   * Full width at half maximum of the specular lobe, radians, in `(0, π)`.
   */
  lobe_fwhm_rad: number;
  /**
   * Refractive index of the interface, `> 1`. Its normal-incidence reflectance is
   * `F0 = ((n − 1) / (n + 1))²`.
   */
  refractive_index: number;
}
/**
 * The light table: an annular Lambertian emitter.
 */
export interface LightTable {
  /**
   * Inner radius, metres (0.125 by default).
   */
  inner_radius_m?: number;
  /**
   * Illumination geometry (`flat_annulus` by default).
   */
  kind?:
    | {
        type: "flat_annulus";
      }
    | {
        /**
         * Radial half-width of the direct LED ring, metres (0.008 by default).
         */
        band_half_width_m?: number;
        type: "direct_ring";
      }
    | {
        /**
         * Inner cylindrical matte-black baffle height at `inner_radius_m`, metres (0.071 by default).
         */
        baffle_height_m?: number;
        /**
         * Concave bowl rise from `inner_radius_m` to `outer_radius_m`, metres (0.075 by default).
         */
        bowl_rise_m?: number;
        /**
         * Diffuse PTFE reflector albedo at the operating wavelength (0.955 by default).
         */
        reflector_albedo?: number;
        /**
         * Optional per-sector relative weights (e.g. 16 sectors for 2-shot multi-shot); `None` = uniform.
         */
        sector_weights?: number[] | null;
        /**
         * Vertical outer side-wall height above the bowl rim, metres (0.039 by default).
         */
        side_wall_height_m?: number;
        type: "indirect_annular";
      };
  /**
   * Outer radius, metres (0.350 by default).
   */
  outer_radius_m?: number;
  /**
   * Where the table is (`auto` by default).
   */
  placement?:
    | "auto"
    | {
        /**
         * The frame `pose` is in.
         */
        frame: "base" | "rig";
        pose: Iso3Schema;
      };
  /**
   * Total radiant power, watts (0: off).
   */
  power_w: number;
}
/**
 * The table in that frame (`frame_se3_table`).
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
/**
 * A marker board circle: on square `(i, j)` (column, row), white or black.
 */
export interface MarkerCircle {
  /**
   * Square column.
   */
  i: number;
  /**
   * Square row.
   */
  j: number;
  /**
   * Disk colour.
   */
  polarity: "white" | "black";
}
/**
 * Gate G24.4: replay closure with no cover and a noise-free linear sensor. Judged: the
 * reprojection RMS and the principal-point-invariant hand-eye translation and rotation
 * (`handeye_invariant_mm`, `handeye_invariant_deg`; the raw `handeye_mm`, `handeye_deg` when the
 * rig has no reference camera).
 */
export interface Closure {
  /**
   * The hand-eye's rotation error, degrees, as calibrated: reported, not judged when
   * `handeye_invariant_deg` is given.
   */
  handeye_deg: number;
  /**
   * The hand-eye's rotation error with the turn the reference camera's principal-point error
   * implies removed, degrees: judged.
   */
  handeye_invariant_deg?: number | null;
  /**
   * The hand-eye's translation error with that turn removed, mm: judged.
   */
  handeye_invariant_mm?: number | null;
  /**
   * The hand-eye's translation error, mm (`rig_se3_base`'s eye-to-hand), as calibrated:
   * reported, not judged when `handeye_invariant_mm` is given.
   */
  handeye_mm: number;
  /**
   * The rig's position error, mm, free of the rotation's lever arm
   * ([`ReplayCalibration::handeye_position_mm`]): reported, not judged.
   */
  handeye_position_mm?: number | null;
  pass: boolean;
  /**
   * The rig's reference camera ([`ReplayCalibration::reference_camera`]).
   */
  reference_camera?: string | null;
  reprojection_rms_px: number;
}
/**
 * The cover the replay's calibration modelled.
 */
export interface CoverReport {
  /**
   * The cell's cover thickness, metres (none without one).
   */
  cell_thickness_m?: number | null;
  model: CoverModel;
  /**
   * The real run's configured cover (its `target.cover`), which the replay's setting replaces.
   */
  run_config?: {
    [k: string]: unknown;
  };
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
 * Where a `placement: auto` table is against the cell (in its station frame).
 */
export interface StationGeometry {
  /**
   * Per camera: its axis's angle from the table's normal (+Z), degrees, and its pupil's
   * distance from the table's axis, metres.
   */
  cameras: StationCamera[];
  /**
   * Every camera looks up (axis within 90° of +Z) from inside the table's hole.
   */
  looks_through_hole: boolean;
  /**
   * The target centre's height above the table over the views, metres: min, median, max.
   *
   * @minItems 3
   * @maxItems 3
   */
  target_height_m: [number, number, number];
  /**
   * The lowest point of the target's extent over the views, metres (≤ 0: it meets the table's
   * plane).
   */
  target_lowest_m: number;
  /**
   * The largest angle between the target's normal and the table's (−Z), degrees, over the
   * views: how far the target turns from facing straight down at the rig.
   */
  target_max_tilt_deg: number;
  /**
   * Views whose target reaches the table's plane.
   */
  views_through_table: number;
}
/**
 * One camera in the station frame.
 */
export interface StationCamera {
  axis_from_vertical_deg: number;
  camera: string;
  radius_m: number;
}
