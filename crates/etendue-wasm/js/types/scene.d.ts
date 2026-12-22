/**
 * DO NOT EDIT: generated from schemas/*.schema.json by `bun run generate:types` (in web/).
 * The source of truth is the Rust types (`etendue-scene`, `etendue-cli::calibrate`).
 */

/**
 * One face of an enclosure, tagged on `type`.
 */
export type EnclosureFace =
  | {
      type: "open";
    }
  | {
      /**
       * Diffuse reflectance, in `[0, 1)`.
       */
      reflectance: number;
      type: "matte";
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
 * A scene: every frame, robot, and entity, version 1.
 *
 * All ids — of frames, robots, rigs, cameras, lasers, lights, targets, parts, and
 * enclosures — share one namespace.
 */
export interface SceneSpec {
  /**
   * A uniform ambient light (absent: none). Needs no version bump: a document without it
   * reads as before.
   */
  ambient?: AmbientSpec | null;
  /**
   * Cameras.
   */
  cameras?: CameraSpec[];
  /**
   * Free-text description.
   */
  description?: string | null;
  /**
   * Enclosures: cells with matte walls (none by default). Needs no version bump: a document
   * without one reads, and is written, as before.
   */
  enclosures?: EnclosureSpec[];
  /**
   * Named auxiliary frames (fixtures, mounting plates, tool offsets).
   */
  frames?: FrameSpec[];
  /**
   * Line lasers.
   */
  lasers?: LaserSpec[];
  /**
   * Light sources.
   */
  lights?: LightSpec[];
  /**
   * Passive mesh parts.
   */
  parts?: PartSpec[];
  /**
   * Camera rigs.
   */
  rigs?: RigSpec[];
  /**
   * Robots.
   */
  robots?: RobotSpec[];
  /**
   * Targets (calibration boards, plain planes).
   */
  targets?: TargetSpec[];
  /**
   * Format version; must be [`SCENE_VERSION`].
   */
  version: number;
}
/**
 * A uniform ambient light: the scene sits in an environment of this radiance in every direction
 * (the sky of a world, or the diffuse light of an unmodelled bright room). It is not a light
 * source with a place; it lights every surface that sees the sphere, and it is mirrored by every
 * glossy one.
 *
 * An absent `ambient` in a scene is no ambient light (radiance 0).
 */
export interface AmbientSpec {
  /**
   * Linear RGB colour, each channel in `[0, 1]` (default white).
   *
   * @minItems 3
   * @maxItems 3
   */
  color?: [number, number, number];
  /**
   * Radiance in W/(m²·sr), uniform over the sphere, `≥ 0` (a surface that sees all of it is
   * irradiated by `π` times this).
   */
  radiance: number;
}
/**
 * A camera. Its projection model is a calibration-rs [`CameraParams`] —
 * the same type calibration-rs calibrates and exports.
 */
export interface CameraSpec {
  /**
   * A polarising film in front of the lens.
   */
  film?: PolariserSpec | null;
  /**
   * Unique id.
   */
  id: string;
  /**
   * The camera's physical optics, if it has them: then its frame is its body's.
   */
  optics?: OpticsSpec | null;
  params: CameraParams;
  /**
   * Parent frame (usually a rig).
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * Image size in pixels, `[width, height]`.
   *
   * @minItems 2
   * @maxItems 2
   */
  resolution: [number, number];
}
/**
 * A linear polariser: a flat film that passes light polarised along its axis.
 *
 * On a light it lies in the emitter's plane, on a camera across its optical axis.
 */
export interface PolariserSpec {
  /**
   * Direction of its axis in the plane of the film, radians from the local +X towards +Y (on a
   * camera +X is to the right in the image and +Y down).
   */
  axis_rad: number;
  /**
   * Extinction ratio, `≥ 1`: the transmittance along the axis over the one across it; default
   * 500.
   */
  extinction?: number;
  /**
   * Share of light polarised along the axis that passes, in `(0, 1]`; default 0.8.
   */
  transmittance?: number;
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
 * Projection / distortion / sensor / intrinsics. With [`optics`](Self::optics), the
 * focal lengths, skew and sensor tilt are the equivalent pinhole the optics give.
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
 * Pose of the camera in its parent (maps camera → parent).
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
 * A rectangular cell with matte inner surfaces.
 */
export interface EnclosureSpec {
  faces?: EnclosureFaces;
  /**
   * Unique id.
   */
  id: string;
  /**
   * Parent frame.
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * Diffuse (Lambertian) reflectance of every inner surface at the working wavelength, in
   * `[0, 1)` (white paint: about 0.56 at 405 nm and 0.9 at 525 nm; PTFE or BaSO₄: 0.95 and
   * more).
   */
  reflectance: number;
  /**
   * Interior extent `[x, y, z]` in metres.
   *
   * @minItems 3
   * @maxItems 3
   */
  size_m: [number, number, number];
}
/**
 * Faces that differ: another reflectance, or open.
 */
export interface EnclosureFaces {
  /**
   * The ceiling, `z = size_m[2]`.
   */
  ceiling?: EnclosureFace | null;
  /**
   * The floor, `z = 0`.
   */
  floor?: EnclosureFace | null;
  /**
   * The wall at `x = +size_m[0]/2`.
   */
  x_max?: EnclosureFace | null;
  /**
   * The wall at `x = −size_m[0]/2`.
   */
  x_min?: EnclosureFace | null;
  /**
   * The wall at `y = +size_m[1]/2`.
   */
  y_max?: EnclosureFace | null;
  /**
   * The wall at `y = −size_m[1]/2`.
   */
  y_min?: EnclosureFace | null;
}
/**
 * A named auxiliary frame — a fixture, a mounting plate, a TCP offset.
 */
export interface FrameSpec {
  /**
   * Unique id (shared namespace with every other entity and robot).
   */
  id: string;
  /**
   * Parent frame.
   */
  parent: string;
  parent_se3_self: Iso3Schema;
}
/**
 * A line laser: a flat fan with a Gaussian-beam cross-section (the
 * `etendue-core` `LaserEntity` parameters).
 */
export interface LaserSpec {
  /**
   * Beam-waist `1/e²` radius, in metres.
   */
  beam_waist_m: number;
  /**
   * The camera that images this laser's line, in a rig with one laser
   * per camera: its laser images and laser-plane calibration use this
   * laser only. Lasers that name cameras must name different ones.
   */
  camera?: string | null;
  /**
   * Fan half-angle in radians, in `(0, π/2)`.
   */
  fan_half_angle: number;
  /**
   * Fan radius, in metres: how far the fan reaches from the laser, the
   * same along every ray.
   */
  fan_length: number;
  /**
   * Unique id.
   */
  id: string;
  /**
   * Parent frame.
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * Optical power in watts, as the camera responds to it (its spectral
   * response at the wavelength folded in), spread evenly over the fan's
   * angle. Only laser images use it; absent, they take etendue-synth's
   * default (0.5 mW).
   */
  power_w?: number | null;
  /**
   * Distance from the laser origin to the waist along each ray, metres:
   * where a focusable laser is focused. Absent, the waist is at the laser.
   */
  waist_distance_m?: number | null;
  /**
   * Emission wavelength in nanometres.
   */
  wavelength_nm: number;
}
/**
 * A light source.
 */
export interface LightSpec {
  /**
   * Linear RGB colour, each channel in `[0, 1]`.
   *
   * @minItems 3
   * @maxItems 3
   */
  color: [number, number, number];
  /**
   * A polarising film over the emitter (an `area` or an `annulus` light).
   */
  film?: PolariserSpec | null;
  /**
   * Unique id.
   */
  id: string;
  /**
   * Parent frame.
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * Radiant power in watts, before its film.
   */
  power_w: number;
  /**
   * Emitter shape.
   */
  shape:
    | {
        /**
         * Emitter radius in metres (`0` = ideal point).
         */
        radius_m: number;
        type: "point";
      }
    | {
        /**
         * Soft-edge fraction of the cone, in `[0, 1]`.
         */
        blend: number;
        /**
         * Full cone angle in radians, in `(0, π)`.
         */
        cone_angle: number;
        type: "spot";
      }
    | {
        /**
         * Extent `[x, y]` in metres.
         *
         * @minItems 2
         * @maxItems 2
         */
        size_m: [number, number];
        type: "area";
      }
    | {
        /**
         * Soft edges: the radiance rolls off towards each edge. Absent = hard
         * edges, a uniform ring.
         */
        edge_taper?: AnnulusTaper | null;
        /**
         * Inner radius `r_in` in metres, `≥ 0` (`0` = a disc).
         */
        inner_radius_m: number;
        /**
         * Outer radius `r_out` in metres, `> inner_radius_m`.
         */
        outer_radius_m: number;
        type: "annulus";
      }
    | {
        /**
         * Inner cylindrical matte-black baffle height at `r_in`, metres (`≥ 0`).
         */
        baffle_height_m: number;
        /**
         * Concave bowl rise from `r_in` to `r_out`, metres (`≥ 0`).
         */
        bowl_rise_m: number;
        /**
         * Inner aperture radius `r_in` in metres (`> 0`).
         */
        inner_radius_m: number;
        /**
         * Outer reflector radius `r_out` in metres (`> inner_radius_m`).
         */
        outer_radius_m: number;
        /**
         * Diffuse reflectance of the bowl and side wall at the operating
         * wavelength, in `(0, 1]` (e.g. `0.955` for PTFE Spectralon at 405 nm).
         */
        reflector_albedo: number;
        /**
         * Optional per-sector relative weights (e.g. 16 sectors for 2-shot
         * complementary illumination). `None` distributes `power_w` uniformly
         * across 16 sectors.
         */
        sector_weights?: number[] | null;
        /**
         * Vertical outer side-wall height above the bowl rim, metres (`≥ 0`).
         */
        side_wall_height_m: number;
        type: "indirect_annular";
      };
}
/**
 * Soft edges of an [`LightShape::Annulus`]: over a width at each edge the
 * radiance rises from zero at the edge to the ring's full radiance as a raised
 * cosine, `t = (1 − cos(π d / w)) / 2` at the distance `d ≤ w` from the edge
 * (`calib-light`'s `edge_taper_m`). The two widths together are at most the
 * ring's own width, so the ramps do not overlap.
 */
export interface AnnulusTaper {
  /**
   * Width of the ramp at the inner edge, metres, `≥ 0` (`0` = a hard edge).
   */
  inner_width_m: number;
  /**
   * Width of the ramp at the outer edge, metres, `≥ 0` (`0` = a hard edge).
   */
  outer_width_m: number;
}
/**
 * A passive rigid part rendered from a mesh (a fixture, a workpiece).
 */
export interface PartSpec {
  /**
   * Unique id.
   */
  id: string;
  /**
   * Mesh file (glTF binary), path relative to the scene file. Vertices
   * are in the part frame, metres.
   */
  mesh: string;
  /**
   * Parent frame.
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * Diffuse reflectance of its surface, in `[0, 1)`: the part renders as a Lambertian
   * surface of it. Absent, the renderer's grey mesh material (as before the field).
   */
  reflectance?: number | null;
}
/**
 * A rigid mount that groups cameras (and optionally lasers). Cameras attach
 * to it with `parent_se3_self = rig_se3_cam`, the direction of calibration-rs
 * `DeviceSpec` `rig_se3_cam`.
 */
export interface RigSpec {
  /**
   * Unique id.
   */
  id: string;
  /**
   * The layout its cameras and lasers were made from, kept so it can be
   * edited again (`RigLayout::expand`). The cameras and lasers are the
   * source of truth; this is not checked against them.
   */
  layout?: RigLayout | null;
  /**
   * Parent frame (e.g. `"world"` or `"<robot>/tool0"` for eye-in-hand).
   */
  parent: string;
  parent_se3_self: Iso3Schema;
}
/**
 * How a rig's cameras (and lasers) are laid out.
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
 * The camera every position gets.
 */
export interface CameraTemplate {
  /**
   * The cameras' physical optics, if they have them.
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
 * A robot placed in a scene.
 *
 * The robot contributes one frame per URDF link, named
 * `"<id>/<link_name>"`. `parent_se3_self` places the manifest's
 * [`base_link`](RobotManifest::base_link) in the parent frame.
 */
export interface RobotSpec {
  /**
   * Unique id (shared namespace with every entity).
   */
  id: string;
  /**
   * Joint positions at `t = 0`, in manifest joint order (rad or m).
   * Defaults to all zeros.
   */
  initial_q?: number[] | null;
  /**
   * Path to the robot's `robot.json` manifest, relative to the scene file.
   */
  manifest: string;
  /**
   * Parent frame of the robot base.
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * Diffuse reflectance of its links, in `[0, 1)`: the robot renders as a Lambertian surface
   * of it. Absent, the renderer's grey mesh material (as before the field).
   */
  reflectance?: number | null;
}
/**
 * A target surface.
 */
export interface TargetSpec {
  /**
   * The pixel display that shows the pattern (an e-paper reader): renders then draw the
   * pattern as the display's pixels show it. Absent, the pattern is drawn exactly, as printed.
   */
  display?: TargetDisplay | null;
  /**
   * What the target is.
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
   * What the target is housed in (the studio's drawing of it; nothing else reads it).
   */
  housing?: TargetHousing | null;
  /**
   * Unique id.
   */
  id: string;
  /**
   * Parent frame (`"world"`, a fixture, or `"<robot>/tool0"` for
   * eye-to-hand).
   */
  parent: string;
  parent_se3_self: Iso3Schema;
  /**
   * How its surface reflects light, and its cover. Absent, renders draw it with fixed ink
   * and paper.
   */
  surface?: SurfaceSpec | null;
}
/**
 * A one-bit pixel display under a planar target's pattern.
 *
 * The display's grid is centred on the target frame's origin with its pixels along the frame's
 * x and y. A pixel is ink when its centre lies in the pattern's ink, paper otherwise: a ring's
 * edge becomes a staircase of the pixel pitch. The ground truth keeps the pattern's own points.
 */
export interface TargetDisplay {
  /**
   * Pixel pitch, metres, `> 0`.
   */
  pixel_pitch_m: number;
  /**
   * Pixels along the target frame's x and y; the pattern's ink must lie within them.
   *
   * @minItems 2
   * @maxItems 2
   */
  resolution_px: [number, number];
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
