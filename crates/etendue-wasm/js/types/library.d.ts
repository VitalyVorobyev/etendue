/**
 * DO NOT EDIT: generated from schemas/*.schema.json by `bun run generate:types` (in web/).
 * The source of truth is the Rust types (`etendue-scene`, `etendue-cli::calibrate`).
 */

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
 * What a planar target is housed in: a plate, or the e-paper reader that displays it.
 *
 * It is for the studio: the body drawn around the target and the check that the pattern fits
 * the display. The ground truth, the render and the calibration do not read it. The readers'
 * dimensions live with the studio (`scene/einkDevices.ts`).
 */
export type TargetHousing =
  | "plate"
  | "pocketbook_inkpad_lite"
  | "pocketbook_inkpad4"
  | "pocketbook_era"
  | "pocketbook_verse_pro";
/**
 * Where a laser line projected on a covered target scatters (calibration-rs's `laser_scatter`,
 * with its names).
 */
export type LaserScatter = "cover_top" | "pattern";

/**
 * One library item. Exactly one of the part fields is set: it names the item's kind.
 */
export interface LibraryItem {
  /**
   * A camera design: optics (when physical), the as-built model and the image size.
   */
  camera?: CameraTemplate | null;
  /**
   * More about it.
   */
  description?: string | null;
  /**
   * A laser-triangulation head.
   */
  head?: HeadDesign | null;
  /**
   * The item's id: its file stem.
   */
  id: string;
  /**
   * A line laser.
   */
  laser?: LaserPart | null;
  /**
   * A lens.
   */
  lens?: LensPart | null;
  /**
   * A flange mount (version 2).
   */
  mount?: MountPart | null;
  /**
   * What it is, for people.
   */
  name: string;
  /**
   * Where this copy came from, when it was copied into a project (version 2).
   */
  origin?: ItemOrigin | null;
  /**
   * A calibration procedure (version 2, ADR 0011).
   */
  procedure?: ProcedurePart | null;
  /**
   * A rig design.
   */
  rig?: RigDesign | null;
  /**
   * A sensor.
   */
  sensor?: SensorPart | null;
  /**
   * Its datasheet (version 2).
   */
  source?: ItemSource | null;
  /**
   * A calibration target.
   */
  target?: TargetPart | null;
  /**
   * Format version, [`LIBRARY_VERSION`].
   */
  version: number;
}
/**
 * The camera model of every position of a layout.
 */
export interface CameraTemplate {
  /**
   * The cameras' physical optics, if they have them (ADR 0008).
   */
  optics?: OpticsSpec | null;
  params: CameraParams;
  /**
   * Image size in pixels, `[width, height]`.
   *
   * @minItems 2
   * @maxItems 2
   */
  resolution: [number, number];
}
/**
 * A camera's physical optics.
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
 * Projection, distortion, sensor and intrinsics.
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
 * A laser-triangulation head: a camera design and a line laser fixed to the camera's body.
 */
export interface HeadDesign {
  camera: CameraTemplate;
  camera_se3_laser: Iso3Schema;
  /**
   * Fan radius, metres: how far the fan reaches from the laser, the same
   * along every ray.
   */
  fan_length_m: number;
  laser: LaserPart;
  /**
   * Where it must work.
   */
  window?: HeadWindow | null;
}
/**
 * The laser's pose in the camera's body frame (its fan in the laser's `y–z` plane,
 * opening about `+z`).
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
 * The laser.
 */
export interface LaserPart {
  /**
   * Beam-waist `1/e²` radius across the line, metres, when known.
   */
  beam_waist_m?: number | null;
  /**
   * Fan half-angle, radians.
   */
  fan_half_angle: number;
  /**
   * Optical power, milliwatts.
   */
  power_mw?: number | null;
  /**
   * Distance from the laser origin to the waist along each ray, metres,
   * for a laser focused at a fixed distance. Absent, the laser is focusable:
   * a head design focuses it (the studio, at the head's aim point).
   */
  waist_distance_m?: number | null;
  /**
   * Emission wavelength, nanometres.
   */
  wavelength_nm: number;
}
/**
 * Where a head must work: a window in its laser plane, measured from the laser's origin.
 */
export interface HeadWindow {
  /**
   * Farthest range, metres.
   */
  far_m: number;
  /**
   * The largest acceptable blur (geometric and diffraction), pixels.
   */
  max_blur_px?: number | null;
  /**
   * Nearest range along the laser's central ray, metres.
   */
  near_m: number;
  /**
   * Width along the laser line, centred on the central ray, metres.
   */
  width_m: number;
}
/**
 * A lens: what a datasheet gives, and the thick-lens data the camera model needs.
 */
export interface LensPart {
  /**
   * Signed distance from H to the entrance pupil, metres (`0` when unknown).
   */
  entrance_pupil_m?: number;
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
   * Diagonal field of view on the sensor it was specified for, degrees.
   */
  fov_diagonal_deg?: number | null;
  /**
   * The widest aperture: the smallest f-number.
   */
  min_f_number: number;
  /**
   * The mount.
   */
  mount: "c_mount" | "cs_mount" | "f_mount" | "m12" | "other";
  /**
   * Spatial frequency at 50 % MTF, line pairs per millimetre.
   */
  mtf50_lp_mm?: number | null;
  /**
   * Signed distance from H′ to H, metres (`0` when unknown: a thin lens).
   */
  principal_gap_m?: number;
}
/**
 * A rigid adapter on a robot's tool flange (ADR 0010 §5): what a rig or a target is mounted
 * through, eye-in-hand or eye-to-hand.
 */
export interface MountPart {
  flange_se3_device: Iso3Schema;
  /**
   * Mass, kilograms, for the payload budget.
   */
  mass_kg?: number | null;
}
/**
 * Where a project's copy of an item came from (ADR 0010 §3).
 */
export interface ItemOrigin {
  /**
   * The layer it was copied from.
   */
  layer: "builtin" | "bank";
  /**
   * Its reference there, `<folder>/<id>`.
   */
  reference: string;
  /**
   * The source's content hash (`etendue_core::library::content_hash`) when it was copied.
   */
  sha256: string;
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
 * A rig: the layout it is designed to, and its units as built when a device was calibrated.
 */
export interface RigDesign {
  /**
   * The units of one device as built (version 3): what the rig expands to instead of its
   * layout, which stays as the nominal design.
   */
  as_built?: BuiltRig | null;
  layout: RigLayout;
}
/**
 * The units of a rig as built (module docs).
 */
export interface BuiltRig {
  /**
   * The cameras, in the layout's order.
   */
  cameras: BuiltCamera[];
  /**
   * The lasers: none, or one per camera in the cameras' order.
   */
  lasers?: BuiltLaser[];
}
/**
 * One camera of a rig as built.
 */
export interface BuiltCamera {
  /**
   * Its physical optics, if it has them; `params` must hold what they derive.
   */
  optics?: OpticsSpec | null;
  params: CameraParams;
  /**
   * Image size in pixels, `[width, height]`.
   *
   * @minItems 2
   * @maxItems 2
   */
  resolution: [number, number];
  rig_se3_camera: Iso3Schema;
}
/**
 * One line laser of a rig as built.
 */
export interface BuiltLaser {
  /**
   * Beam-waist `1/e²` radius, metres.
   */
  beam_waist_m: number;
  /**
   * Fan half-angle, radians, in `(0, π/2)`.
   */
  fan_half_angle: number;
  /**
   * Fan radius, metres.
   */
  fan_length: number;
  /**
   * Optical power, watts.
   */
  power_w?: number | null;
  rig_se3_laser: Iso3Schema;
  /**
   * Distance from the laser origin to the waist along each ray, metres.
   */
  waist_distance_m?: number | null;
  /**
   * Wavelength, nanometres.
   */
  wavelength_nm: number;
}
/**
 * The layout, its camera (and lasers) included: a rig of identical units.
 */
export interface RigLayout {
  camera: CameraTemplate;
  /**
   * Number of cameras: 1 (mono), 2 (stereo), 3, 6, …
   */
  count: number;
  /**
   * Which way each camera's image +X points.
   */
  image_x?: "tangential" | "tangential_cw" | "radial" | "common";
  /**
   * One laser per camera, if any.
   */
  lasers?: LaserLayout | null;
  /**
   * Azimuth of camera 0 about the rig axis, radians.
   */
  phase_rad?: number;
  /**
   * Distance of each camera from the rig axis, metres (`0` only for one
   * camera).
   */
  radius_m: number;
  /**
   * Angle between each camera's axis and the rig axis, radians; default
   * `atan(radius / working_distance)`.
   */
  tilt_rad?: number | null;
  /**
   * Where the camera axes meet the rig axis (with the default tilt), and
   * where the lasers aim: `(0, 0, working_distance_m)` in the rig frame.
   */
  working_distance_m: number;
}
/**
 * One line laser per camera.
 */
export interface LaserLayout {
  /**
   * Radial offset of each laser's trace from the rig axis at `working_distance_m`, metres
   * (unused with `camera_se3_laser`). When absent, defaults to `radius_m` for rings of 3 or
   * more cameras (forming a regular polygon around the working point instead of all planes
   * intersecting in the middle) and `0` otherwise; pass `Some(0.0)` to aim through the axis.
   */
  aim_radius_m?: number | null;
  /**
   * Azimuth of laser `i` relative to camera `i`, radians (unused with `camera_se3_laser`).
   */
  azimuth_rad?: number;
  /**
   * Beam-waist `1/e²` radius, metres.
   */
  beam_waist_m: number;
  /**
   * Each laser fixed to its camera's body at this pose, as a head carries it; otherwise it
   * stands on the ring, aimed at the working point.
   */
  camera_se3_laser?: Iso3Schema | null;
  /**
   * Fan half-angle, radians, in `(0, π/2)`.
   */
  fan_half_angle: number;
  /**
   * Fan radius, metres: how far the fan reaches from the laser, the same
   * along every ray.
   */
  fan_length: number;
  /**
   * Optical power, watts (`LaserSpec::power_w`).
   */
  power_w?: number | null;
  /**
   * Distance of each laser from the rig axis, metres (unused with `camera_se3_laser`).
   */
  radius_m?: number;
  /**
   * Distance from the laser origin to the waist along each ray, metres:
   * where a focusable laser is focused. Absent, the waist is at the laser.
   */
  waist_distance_m?: number | null;
  /**
   * Wavelength, nanometres.
   */
  wavelength_nm: number;
}
/**
 * An image sensor.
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
 * Where an item's data comes from: its datasheet, for people.
 */
export interface ItemSource {
  /**
   * The datasheet.
   */
  datasheet_url?: string | null;
  /**
   * Anything else: how a value was measured, what was assumed.
   */
  notes?: string | null;
  /**
   * The maker's part number.
   */
  part_number?: string | null;
  /**
   * The maker.
   */
  vendor?: string | null;
}
/**
 * A calibration target.
 */
export interface TargetPart {
  /**
   * What it is, as a scene target holds it.
   */
  geometry:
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
      };
  /**
   * What the target is housed in, as [`crate::TargetSpec::housing`].
   */
  housing?: TargetHousing | null;
  /**
   * Its surface optics, as a scene target holds them; a target made from the part copies
   * them.
   */
  surface?: SurfaceSpec | null;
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
 * The optics of a target's surface.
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
