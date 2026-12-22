/**
 * `@etendue/wasm` — the etendue kernel in WebAssembly: scene validation, scenario baking
 * (kinematics), and camera projection. All math is the Rust crates'
 * (`etendue-kinematics`, `vision-calibration-core`); this package only marshals.
 *
 * ```ts
 * import init, { EtendueScene } from "@etendue/wasm";
 * await init();
 * const scene = new EtendueScene(sceneSpec, [{ id: "ur5e", manifest, urdf }]);
 * const baked = scene.bake(scenarioSpec);
 * ```
 *
 * @packageDocumentation
 */

import type { InitInput, InitOutput, SyncInitInput } from "./etendue_wasm.js";
import type {
  CameraParams,
  CameraSpec,
  Iso3Schema,
  LaserSpec,
  OpticsSpec,
  RigLayout,
  SceneSpec,
} from "./types/scene.js";
import type { GeneratorSpec, ScenarioSpec } from "./types/scenario.js";
import type { BakedScenario } from "./types/baked-scenario.js";
import type { RobotManifest } from "./types/robot-manifest.js";
import type { MotionReport } from "./types/motion-report.js";

export type * from "./types/scene.js";
export type { AngleSteps, GeneratorSpec, ScenarioSpec, Step, Visibility } from "./types/scenario.js";
export type { BakedScenario, BakedRobot, BakedSample, CaptureEvent } from "./types/baked-scenario.js";
export type * from "./types/motion-report.js";
export type {
  LibraryItem,
  HeadDesign,
  HeadWindow,
  SensorPart,
  LensPart,
  LaserPart,
  TargetPart,
  RigDesign,
  MountPart,
  ItemSource,
  ItemOrigin,
  ProcedurePart,
  Stage,
  CameraChoice,
  FixLists,
  Freedoms,
  SolverChoice,
  Loss,
  Seed,
  Seeds,
} from "./types/library.js";
export type { ProjectManifest, ProjectDefaults } from "./types/project.js";
export type { BankManifest } from "./types/bank.js";
export type { CaptureExport, CaptureRow } from "./types/captures.js";
export type { ProblemRules, ProcedureRules, SeedSlotRules, ShapeRule } from "./types/procedure-rules.js";
export type {
  RobotManifest,
  ManifestJoint,
  ManifestLicense,
  ManifestSource,
  ManifestVisual,
} from "./types/robot-manifest.js";

/**
 * Load the wasm module (browser). Resolves the `.wasm` next to this file unless given
 * `module_or_path`. Call once before constructing an {@link EtendueScene}.
 */
export default function init(input?: { module_or_path?: InitInput | Promise<InitInput> }): Promise<InitOutput>;

/** Load the wasm module synchronously from its bytes or a compiled module (Node, workers). */
export function initSync(input: { module: SyncInitInput }): InitOutput;

/** An SE(3) in the wire form `{rotation: [qx, qy, qz, qw], translation: [tx, ty, tz]}`. */
export type Iso3 = Iso3Schema;

/** The contents of one robot's asset files, for the scene robot `id`. */
export interface RobotSource {
  /** The scene robot this model is for (`SceneSpec.robots[].id`). */
  id: string;
  /** The parsed `robot.json`. */
  manifest: RobotManifest;
  /** The URDF text the manifest points to. */
  urdf: string;
}

/** Which image coordinate names a pixel's centre: `i` (`"integer"`) or `i + ½` (`"half"`).
 * Decided by probe P4-2 (etendue ADR 0004); until then every caller states it. */
export type PixelCentre = "integer" | "half";

/** How to choose a canonical render camera (etendue-synth `CanonicalSpec`). */
export interface CanonicalSpec {
  /** Canonical pixels per target pixel at the image centre, ≥ 1. Default 1. */
  supersample?: number;
  /** Extra field of view as a fraction of each half-extent. Default 0.02. */
  margin?: number;
  /** Scan spacing in target pixels for the coverage search. Default 8. */
  scan_step_px?: number;
}

/** The canonical render camera (etendue-synth `CanonicalCamera`): a centred, square-pixel pinhole. */
export interface CanonicalCamera {
  /** calibration-rs parameters: pinhole, no distortion, identity sensor, `fx = fy`, `skew = 0`. */
  params: CameraParams;
  /** `[width, height]` in canonical pixels. */
  resolution: [number, number];
  pixel_centre: PixelCentre;
}

/** A camera's canonical render camera and remap LUT. */
export interface Remap {
  canonical: CanonicalCamera;
  /**
   * Row-major, two values per target pixel: the canonical-image coordinate to sample for that
   * pixel (`NaN` where none). `2 · width · height` floats, the RG32F texture layout.
   */
  lut: Float32Array;
}

/** Why a generated candidate pose was kept or not. */
export type CandidateStatus =
  | { status: "ok" }
  | { status: "unreachable" }
  | { status: "near_limit"; joint: string; margin: number }
  | { status: "near_singular"; sigma: number }
  | { status: "not_visible"; camera: string; visible: number; total: number };

/** One candidate sensor placement (etendue-synth `poses::Candidate`). */
export interface Candidate {
  radius_m: number;
  theta_rad: number;
  phi_rad: number;
  roll_rad: number;
  /** Where the sensor would be. */
  world_se3_sensor: Iso3;
  /** The tool pose that places it, in the robot's base frame. */
  base_se3_tool: Iso3;
  /** The joint configuration, when the robot reaches it. */
  q?: number[];
  /** Found only from an IK restart seed: possibly another branch than its neighbours. */
  ik_restart?: boolean;
  status: CandidateStatus;
  /** Its capture id, when kept. */
  capture?: string;
}

/** What `EtendueScene.generatePoses` produced. */
export interface GeneratedPoses {
  candidates: Candidate[];
  scenario: ScenarioSpec;
}

/** How `EtendueScene.planPoses` plans (etendue-synth `PlanSpec`). */
export interface PlanSpec {
  /** How many poses to keep. */
  budget: number;
  /** The pixel noise σ the prediction assumes (default 0.5); it scales every σ alike. */
  noise_px?: number;
}

/** What `EtendueScene.planPoses` chose, and how it compares (etendue-synth `Planned`). */
export interface PlannedPoses {
  /** The chosen candidates' capture ids, in the order the planner picked them. */
  chosen: string[];
  /** The predicted system σ (mm) after each pick: `sigma_mm[k]` with `k + 1` poses. */
  sigma_mm: number[];
  /** The system σ (mm) of the generator's grid thinned evenly to the budget. */
  grid_sigma_mm: number;
  /** The thinned grid's system σ (mm) with `k + 1` poses; `null` where it is undetermined. */
  grid_sigma_curve_mm: (number | null)[];
  /** The thinned grid's capture ids. */
  grid: string[];
  /** The system σ (mm) of every feasible candidate. */
  all_sigma_mm: number;
  /** Feasible candidates. */
  feasible: number;
  /** Each parameter's label (calibration-rs's names: `cam0.fx`, `gripper_se3_rig.tx`, …). */
  labels: string[];
  /** Each parameter's predicted σ with the chosen poses (px, radians, metres). */
  sigma: number[];
  /** The chosen poses as a stop-and-shoot scenario, in the generator's tour order. */
  scenario: ScenarioSpec;
}

/** A target surface as triangles (`EtendueScene.targetMesh`). */
export interface TargetMesh {
  /** Vertex positions, xyz, metres, in the target frame. */
  positions: Float32Array;
  /** Vertex normals, xyz, outward. */
  normals: Float32Array;
  /** Triangles, three vertex indices each, counter-clockwise from outside. */
  indices: Uint32Array;
  /** Per triangle: 1 ink, 0 paper. */
  dark: Uint8Array;
}

/** A target feature point (etendue-synth `BoardPoint`). */
export interface TargetPoint {
  /** On the surface: `[x, y]` of a planar target; a PuzzlePole's unrolled `[z, arc]`. */
  position_m: [number, number];
  /** In the target frame, for a target that is not planar. */
  xyz_m?: [number, number, number];
  /** The outward normal there, for a target that is not planar. */
  normal?: [number, number, number];
  /** calib-targets' grid label. */
  grid?: [number, number];
  /** calib-targets' point id. */
  id?: number;
}

/** A PuzzlePole circumference calib-targets supports, with its seam row. */
export interface PolePeriod {
  squares: number;
  start_row: number;
}

/** The PuzzlePole circumferences calib-targets supports (`circumference_squares`, `start_row`). */
export function poleCircumferences(): PolePeriod[];

/** One validation problem, located by document path (e.g. `cameras[1].params`). */
export interface Issue {
  path: string;
  message: string;
}

/** What every function of this package throws. */
export interface EtendueError extends Error {
  /**
   * `parse` — a document is not valid JSON or does not match its schema;
   * `invalid` — it parsed but failed validation (see `issues`);
   * `kinematics` — a robot model, IK, or scenario step failed;
   * `input` — bad call arguments.
   */
  kind: "parse" | "invalid" | "kinematics" | "input";
  /** For `invalid`: which document (`scene`, `scenario`, `robot \`id\` manifest`). */
  document?: string;
  /** For `invalid`: every problem found. */
  issues?: Issue[];
}

/**
 * The cameras (`<rigId>_cam<i>`) and lasers (`<rigId>_laser<i>`, each linked to its camera) of a
 * rig layout, attached to rig `rigId`: mono, stereo, or a ring of cameras around the rig's +Z axis
 * converging on the working point (etendue-scene `RigLayout::expand`).
 *
 * @throws {@link EtendueError} `kind: "invalid"` for a layout that does not validate.
 */
export function expandRig(layout: RigLayout | string, rigId: string): { cameras: CameraSpec[]; lasers: LaserSpec[] };

/**
 * The cameras and lasers of a library rig design, attached to rig `rigId`: its units as built
 * (library version 3, `as_built`) when it has them, else its layout's (etendue-scene
 * `RigDesign::expand`).
 *
 * @throws {@link EtendueError} `kind: "invalid"` for a layout that does not validate.
 */
export function expandRigDesign(
  design: import("./types/library.js").RigDesign | string,
  rigId: string,
): { cameras: CameraSpec[]; lasers: LaserSpec[] };

/** One camera's view of its laser's line on the plane `z = height_m` (etendue-core `assembly::StripeAt`). */
export interface StripeAt {
  height_m: number;
  pixel: [number, number];
  /** The line's tangent from the image +X, rad, in (−π/2, π/2]. */
  angle_rad: number;
  visible: boolean;
  triangulation_rad: number;
  lit_columns: [number, number] | null;
}

/** The polygon the laser lines draw on the plane `z = height_m` (etendue-core `assembly::PolygonAt`). */
export interface PolygonAt {
  height_m: number;
  /** Mean distance of the lines from the axis, m, negative once the planes have crossed it. */
  inradius_m: number;
  /** The sides' spread, `(longest − shortest) / mean`. */
  side_spread: number;
  centre_offset_m: number;
}

/** How a rig's lasers are assembled with its cameras (etendue-core `assembly::Assembly`). */
export interface Assembly {
  pairs: { camera: string; laser: string; stripes: StripeAt[] }[];
  polygons: PolygonAt[];
}

/**
 * How a rig's lasers are assembled with its cameras (etendue-core `assembly::check_units`): the
 * units in a rig frame named `rig` (a laser's parent is `rig` or one of the cameras), measured on
 * the planes `z = h` of `heights` (metres, along the rig's +Z).
 *
 * @throws {@link EtendueError} `kind: "input"` for units that do not pair or build.
 */
export function rigAssembly(cameras: CameraSpec[], lasers: LaserSpec[], heights: number[]): Assembly;

/** The lens's points on a camera body's axis: metres from the image-plane datum (the sensor pivot, `z = 0`), `+z` toward the object. */
export interface CardinalPoints {
  /** H′. */
  rear_principal: number;
  /** H. */
  front_principal: number;
  /** E, the centre of projection. */
  entrance_pupil: number;
  /** E′. */
  exit_pupil: number;
  /** F′. */
  rear_focal: number;
  /** F. */
  front_focal: number;
}

/** What a camera's optics give (ADR 0008). */
export interface DerivedOptics {
  /** The equivalent pinhole about the entrance pupil: what the camera's `params` must hold. */
  params: CameraParams;
  /** The projection frame (entrance pupil) in the camera's body frame. */
  mech_se3_projection: Iso3Schema;
  cardinal_points: CardinalPoints;
  /** H′ to the sensor at this focus (m). */
  image_distance_m: number;
  /** H to the plane in focus (m). */
  object_distance_m: number;
  /** Lateral magnification at this focus. */
  magnification: number;
  /** Exit over entrance pupil diameter. */
  pupil_magnification: number;
  entrance_pupil_diameter_m: number;
  exit_pupil_diameter_m: number;
  /** `N · (1 + m / m_p)`. */
  working_f_number: number;
}

/**
 * What `optics` give a camera built as `params`: its principal point and distortion are kept,
 * its focal lengths, skew and sensor tilt derived. A camera with optics must store the returned
 * `params` (`etendue-core::from_scene`).
 *
 * @throws {@link EtendueError} `kind: "input"` for optics that are not physical.
 */
export function deriveOptics(optics: OpticsSpec | string, params: CameraParams | string): DerivedOptics;

/** A linear polariser on the light or on the camera. */
export interface FilmSpec {
  /** Its axis about the ray, radians from the direction across the plane of incidence. */
  angle_rad: number;
  /** Transmittance along its axis, in (0, 1]. */
  transmittance: number;
  /** Extinction ratio, 1 or more. */
  extinction: number;
}

/** What a surface is lit and seen by; angles in radians from its normal, in the plane of incidence. */
export interface ReflectionGeometry {
  /** In [0, π/2). */
  light_rad: number;
  /** In (−π/2, π/2); negative on the mirror side. */
  view_rad: number;
  /** The light's apparent size, full width. */
  light_size_rad: number;
  /** Share of the diffuse light whose polarisation the print scrambles, in [0, 1]. */
  depolarisation: number;
  light_film?: FilmSpec | null;
  camera_film?: FilmSpec | null;
}

/** A surface seen from one direction; BRDFs in sr⁻¹. */
export interface SeenSurface {
  view_rad: number;
  /** Diffuse BRDF of the pattern's light state, and of its dark one. */
  white: number;
  black: number;
  /** BRDF of the interface's mirror lobe, the same over both. */
  mirrored: number;
  /** Michelson contrast of light to dark, the mirror lobe over both. */
  contrast: number;
  /** Degree of linear polarisation of the light state's light, before the camera's film. */
  polarised: number;
}

/** How a surface reflects at one geometry. */
export interface SurfaceReflection {
  seen: SeenSurface;
  /** Over the plane of incidence, a degree apart. */
  curve: SeenSurface[];
  /** Over the hemisphere, row by row: polar angle by azimuth. */
  lobes: { polar_rad: number[]; azimuth_rad: number[]; white: number[]; mirrored: number[] };
  /** The asked geometry without films, with parallel ones and with crossed ones. */
  films: { none: SeenSurface; parallel: SeenSurface; crossed: SeenSurface };
  /** Share of the light the face mirrors at the light's angle, through the films. */
  mirror_reflectance: number;
  /** How far the cover's refraction shifts the pattern at the asked direction (m). */
  shift_m: number;
}

/**
 * How a target's surface reflects one light into one viewer, with polarising films on either.
 *
 * @throws {@link EtendueError} `kind: "input"` for a geometry out of range.
 */
export function surfaceReflection(
  surface: import("./types/scene.js").SurfaceSpec,
  geometry: ReflectionGeometry,
): SurfaceReflection;

/**
 * Parse and check a library item (`library/<folder>/<id>.json`, ADR 0009): its version first,
 * then its fields, its single part, and a camera design's params against its optics.
 *
 * @throws {@link EtendueError} `kind: "invalid"` with every problem found.
 */
export function validateLibraryItem(text: string | object): import("./types/library.js").LibraryItem;

/**
 * The rules of calibration procedures: per workflow, whether it is a rig, hand-eye or laser
 * workflow, the options (`Freedoms`) it takes and its seed slots; per seed slot, the seeds it
 * takes; per dataset shape, the one-stage workflow. The same table checks a procedure
 * (`validateLibraryItem`), so an editor built on it offers only what checks.
 */
export function procedureRules(): import("./types/procedure-rules.js").ProcedureRules;

/**
 * The SHA-256 (hex) of a library item's content, `origin` left out (ADR 0010 §3): what a
 * project's copy records of its source, so the studio can tell when the source has changed.
 *
 * @throws {@link EtendueError} `kind: "invalid"` for an item that does not check.
 */
export function libraryItemHash(item: string | object): string;

/** A 2-D point or direction of a head's section, `[s, z]` (m): `z` along the camera axis. */
export type SectionPoint = [number, number];

/** A line of a head's section. */
export interface SectionLine {
  point: SectionPoint;
  direction: SectionPoint;
}

/** One traced ray of a head's section: object → entrance pupil → exit pupil → sensor. */
export interface SectionRay {
  kind: "chief" | "marginal";
  object: SectionPoint;
  entrance: SectionPoint;
  exit: SectionPoint;
  /** The object's image, which every ray from it passes through. */
  image: SectionPoint;
  on_sensor: SectionPoint;
}

/**
 * A head's Scheimpflug drawing, in the plane through the camera axis perpendicular to the laser
 * plane (`etendue_core::head::Section`). Coordinates `[s, z]` in metres, in the camera's body
 * frame.
 */
export interface HeadSection {
  /** The section's `s` axis in the camera's body frame. */
  s_axis: [number, number, number];
  cardinal_points: CardinalPoints;
  entrance_radius: number;
  exit_radius: number;
  /** The sensor where the section cuts it. */
  sensor: [SectionPoint, SectionPoint];
  /** The plane of best focus's trace. */
  focus: SectionLine;
  laser_origin: SectionPoint;
  laser_central: SectionPoint;
  laser_trace: SectionLine;
  /** The window's range on the laser trace. */
  window: [SectionPoint, SectionPoint] | null;
  /** The hinge rule: these share a height when the Scheimpflug condition holds. */
  sensor_at_rear_principal: SectionPoint | null;
  focus_at_front_principal: SectionPoint | null;
  /** Rays from the entrance pupil through the sensor's ends. */
  field: [SectionLine, SectionLine];
  rays: SectionRay[];
  /** Near and far polylines where the blur reaches the limit. */
  depth_of_field: [SectionPoint[], SectionPoint[]] | null;
  /** The same camera in 3-D, in its body frame (m). */
  solid: HeadSolid;
}

/** A head's camera in 3-D, in its body frame (m), for an anatomy view. */
export interface HeadSolid {
  /** The sensor's corners, at pixels (0, 0), (w, 0), (w, h) and (0, h). */
  sensor: [Vec3, Vec3, Vec3, Vec3];
  /** The field's edge rays from the entrance pupil, through those corners. */
  field: { point: Vec3; direction: Vec3 }[];
  /** The plane of best focus: a point on it and its unit normal. */
  focus: { point: Vec3; normal: Vec3 };
}

type Vec3 = [number, number, number];

/** A head's samples over its window: one value per sample, `across` × `along`, row by row from the nearest range. */
export interface HeadMap {
  across: number;
  along: number;
  /** 1 where the camera sees the point (in front, on the sensor, within the fan). */
  visible: Uint8Array;
  /** Geometric blur. */
  coc_px: Float64Array;
  /** Diffraction blur (the Airy diameter). */
  airy_px: Float64Array;
  /** Both, root sum of squares. */
  blur_px: Float64Array;
  /** Metres per pixel along the laser line. */
  lateral_m_per_px: Float64Array;
  /** Depth per pixel of stripe displacement across the line. */
  depth_m_per_px: Float64Array;
  triangulation_rad: Float64Array;
  /** The beam's 1/e² thickness imaged across the stripe (NaN without a known waist). */
  beam_px: Float64Array;
  /** Where each sample images (px; NaN behind the camera). */
  pixel_u: Float64Array;
  pixel_v: Float64Array;
}

/** How a head's stripe is exposed (P22b). The laser's power is the design's `laser.power_mw`. */
export interface StripeExposure {
  /** Exposure time (s). */
  exposure_s: number;
  /** The surface's Lambertian reflectance, in [0, 1] (default 0.5). */
  reflectance?: number;
  /** The sensor's radiometric data, named as a library sensor part names them. */
  sensor: {
    /** Used at every wavelength without a curve. */
    peak_qe?: number;
    /** `[[nm, qe], …]`, interpolated at the laser's wavelength. */
    qe_curve?: [number, number][];
    well_depth_e: number;
    read_noise_e: number;
    dark_current_e_per_s?: number;
  };
}

/** A head's stripe at the peak pixel over a window, in {@link HeadMap}'s order (NaN without a known beam waist). */
export interface StripeMap {
  across: number;
  along: number;
  /** 1 where the camera sees the point. */
  visible: Uint8Array;
  /** Peak irradiance across the stripe on the surface (W/m²). */
  irradiance_w_m2: Float64Array;
  /** The share of the stripe's power across it in the peak pixel. */
  pixel_fraction: Float64Array;
  /** Power into the peak pixel (W). */
  pixel_power_w: Float64Array;
  /** Signal electrons, dark electrons and the noise (shot, dark and read; electrons RMS). */
  signal_e: Float64Array;
  dark_e: Float64Array;
  noise_e: Float64Array;
  snr: Float64Array;
  /** 1 where signal and dark electrons fill the well. */
  saturated: Uint8Array;
}

/** A stripe map at its dimmest and brightest visible points, and the settings a target SNR asks for. */
export interface StripeSummary {
  /** The visible points' share that saturates. */
  saturated_share: number;
  min_signal_e: number | null;
  min_snr: number | null;
  max_signal_e: number | null;
  max_snr: number | null;
  target_snr: number;
  /** The exposure (s) that gives the dimmest point the target SNR, at the design's power. */
  exposure_for_target_s: number | null;
  /** The laser power (W) that does, at this exposure. */
  power_for_target_w: number | null;
  /** The exposure (s) and the power (W) at which the brightest point fills its well. */
  saturating_exposure_s: number | null;
  saturating_power_w: number | null;
}

/** The noise of synthesised observations (etendue-synth `ObservationNoise`); every field defaults to 0. */
export interface ObservationNoise {
  /** Target-point pixel noise per axis (px). */
  pixel_sigma_px?: number;
  /** Share of seen points that are outliers, in [0, 1]. */
  outlier_fraction?: number;
  /** An outlier's displacement per axis (px). */
  outlier_sigma_px?: number;
  /** Share of seen points the detector misses, in [0, 1]. */
  dropout_fraction?: number;
  /** Laser-stripe pixel noise per axis (px). */
  laser_sigma_px?: number;
  /** The robot's TCP rotation error per rotation-vector component (rad). */
  robot_rot_sigma_rad?: number;
  /** The robot's TCP translation error per axis (m). */
  robot_trans_sigma_m?: number;
  seed?: number;
}

/** One observed target point. */
export interface ObservedPoint {
  /** Index into the target's points. */
  point: number;
  target_xyz: [number, number, number];
  pixel: [number, number];
  /** Present (true) when it was made an outlier. */
  outlier?: boolean;
}

/** One camera's observations in one capture. */
export interface ObservedView {
  camera: string;
  /** None when fewer than four were seen. */
  points: ObservedPoint[];
  /** The laser stripe's pixels; none when fewer than two were seen. */
  laser: [number, number][];
}

export interface ObservedCapture {
  id: string;
  /** The robot's reported TCP, if a robot carries the rig or the target. */
  base_se3_tcp: Iso3Schema | null;
  /** One per camera, in the scene's order. */
  views: ObservedView[];
}

/** What a detector and a robot controller would report of a scenario (etendue-synth `Observations`). */
export interface Observations {
  noise: Required<ObservationNoise>;
  captures: ObservedCapture[];
}

/** A robot's TCP and how far from singular it is. */
export interface RobotTcp {
  base_se3_tcp: Iso3Schema;
  /** Yoshikawa's √det(J Jᵀ): 0 at a singularity. */
  manipulability: number;
}

/** Overrides of the IK solver's defaults. */
export interface IkOptions {
  max_iterations?: number;
  /** Converged within this TCP position error (m); default 1e-10. */
  tol_translation?: number;
  /** … and this rotation error (rad); default 1e-10. */
  tol_rotation?: number;
  /** Largest joint change per step (rad or m); default 0.3. */
  max_step?: number;
  /** Further attempts from spread seeds when the seed's fails; default 16. */
  restarts?: number;
}

/** What IK found. */
export interface IkAnswer {
  converged: boolean;
  /** The solution, or the seed when it did not converge. */
  q: number[];
  iterations: number;
  translation_error: number | null;
  rotation_error: number | null;
  /** At `q`. */
  manipulability: number;
}

/** A box in a rig's frame and its voxels. */
export interface CoverageGrid {
  /** Minimum corner (m). */
  min: [number, number, number];
  /** Maximum corner (m). */
  max: [number, number, number];
  /** Voxels along x, y and z (1–512 each). */
  n: [number, number, number];
}

/** What counts as seeing a voxel. */
export interface CoverageCriteria {
  /** The most total blur (geometric and diffraction) a camera may have there (px); default 2. */
  max_blur_px?: number;
  /** The Airy disc's wavelength for a camera without a laser of its own (nm); default 550. */
  wavelength_nm?: number;
}

/** A rig's coverage: one count per voxel, x fastest, then y, then z. */
export interface RigCoverage {
  grid: CoverageGrid;
  /** How many cameras see the voxel sharply. */
  views: Uint8Array;
  /** How many (laser, camera) pairs see their own laser line in the voxel. */
  lit: Uint8Array;
}

/**
 * What a rig covers over `grid` (in the rig's frame): per voxel, the cameras that see it and the
 * pairs that measure it. Physical cameras see within `max_blur_px`; pinhole cameras have no blur.
 *
 * @throws {@link EtendueError} for a layout that does not validate or a bad grid.
 */
export function rigCoverage(
  layout: import("./types/scene.js").RigLayout | string,
  grid: CoverageGrid,
  criteria?: CoverageCriteria,
): RigCoverage;

/**
 * Where a rig camera is sharp along its own axis, as {@link rigCoverage} judges it: depth `z` in
 * the camera's mechanical frame (m).
 */
export type Sharpness =
  /** A pinhole, or a limit no defocus reaches. */
  | { kind: "everywhere" }
  /** Diffraction alone is over the limit. */
  | { kind: "nowhere" }
  /** From `near` to `far` (`null`: to infinity). */
  | { kind: "between"; near: number; far: number | null };

/**
 * Where each of a rig's cameras is sharp along its axis, in the order the layout expands them.
 *
 * @throws {@link EtendueError} for a layout that does not validate.
 */
export function rigSharpness(
  layout: import("./types/scene.js").RigLayout | string,
  criteria?: CoverageCriteria,
): Sharpness[];

/** A camera setting of a head. */
export interface HeadSetting {
  /** Physical sensor tilt `[τx, τy]` (rad). */
  tilt: [number, number];
  /** From the image-plane datum (m). */
  focus_distance_m: number;
  f_number: number;
}

/** What the head optimiser found. */
export interface HeadOptimum {
  start: HeadSetting;
  start_worst_blur_px: number;
  best: HeadSetting;
  worst_blur_px: number;
  iterations: number;
  converged: boolean;
}

type HeadDesignDoc = import("./types/library.js").HeadDesign;

/**
 * A head's samples over a window (the design's when `window` is null): blur, resolution and
 * triangulation at every point of an `across` × `along` grid in its laser plane.
 *
 * @throws {@link EtendueError} for a head without optics or without a window.
 */
export function headMap(
  design: HeadDesignDoc | string,
  window: import("./types/library.js").HeadWindow | string | null,
  across: number,
  along: number,
): HeadMap;

/**
 * A head's stripe radiometry over a window (the design's when `window` is null): electrons, noise,
 * SNR and saturation of the peak pixel at every point of an `across` × `along` grid.
 *
 * @throws {@link EtendueError} for a head without a window or a laser power, a sensor without a
 * QE, or an exposure out of its physical range.
 */
export function headStripeMap(
  design: HeadDesignDoc | string,
  window: import("./types/library.js").HeadWindow | string | null,
  across: number,
  along: number,
  exposure: StripeExposure,
): StripeMap;

/**
 * {@link headStripeMap}'s dimmest and brightest visible points, and the exposure and laser power
 * that give the dimmest `targetSnr`, and that saturate the brightest.
 *
 * @throws {@link EtendueError} as {@link headStripeMap}.
 */
export function headStripeSummary(
  design: HeadDesignDoc | string,
  window: import("./types/library.js").HeadWindow | string | null,
  across: number,
  along: number,
  exposure: StripeExposure,
  targetSnr: number,
): StripeSummary;

/**
 * A head's Scheimpflug drawing: rays traced from the laser's central ray at `probes` (m), and the
 * depth of field for `blur_limit_px` when given.
 *
 * @throws {@link EtendueError}
 */
export function headSection(
  design: HeadDesignDoc | string,
  options?: { probes?: number[]; blur_limit_px?: number },
): HeadSection;

/**
 * The setting that puts a head's plane of best focus on its laser plane (the Scheimpflug
 * condition) at its f-number.
 *
 * @throws {@link EtendueError} when the laser plane contains the camera's axis.
 */
export function headScheimpflug(design: HeadDesignDoc | string): HeadSetting;

/**
 * The tilt (when free), focus and f-number (within `f_number_range`) that minimise the worst blur
 * over the design's window while the camera sees all of it. Starts from the Scheimpflug condition
 * and never ends worse.
 *
 * @throws {@link EtendueError}
 */
export function headOptimise(
  design: HeadDesignDoc | string,
  search: { grid: [number, number]; f_number_range?: [number, number]; tilt_free: boolean },
): HeadOptimum;

/**
 * `design` with its camera at `setting`: the optics' tilt, focus and f-number set, and the
 * camera's params derived again.
 *
 * @throws {@link EtendueError}
 */
export function headApply(design: HeadDesignDoc | string, setting: HeadSetting): HeadDesignDoc;

/** Whether `error` was thrown by this package. */
export function isEtendueError(error: unknown): error is EtendueError;

/**
 * A loaded, validated scene: the scene, one robot model per scene robot, and one
 * calibration-rs camera model per camera. Holds wasm memory; call {@link EtendueScene.free}
 * (or use `using`) when done.
 */
export class EtendueScene {
  /**
   * Parse and validate `scene` and its robots, as `etendue validate` does. Documents may be
   * objects or JSON text.
   *
   * @throws {@link EtendueError}
   */
  constructor(scene: SceneSpec | string, robots: RobotSource[] | string);

  /**
   * Replace the scene, keeping the robot models (no URDF is re-parsed): the edit path of an
   * editor. The new scene must name the same robot ids; to add or remove a robot, construct a
   * new session. On error the session is unchanged.
   *
   * @throws {@link EtendueError}
   */
  updateScene(scene: SceneSpec | string): void;

  /**
   * Where camera `cameraId`'s projection frame (its entrance pupil) sits in its body's frame;
   * `undefined` for a camera without optics. The session works in projection frames: a baked
   * camera frame is the projection frame, so its body is at `baked · mechSe3Projection⁻¹`.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera.
   */
  mechSe3Projection(cameraId: string): Iso3Schema | undefined;

  /** Robot `robotId`'s links (URDF names), in the order `robotLinkPoses` gives them. */
  robotLinks(robotId: string): string[];

  /**
   * `base_se3_link` of every link of robot `robotId` at joints `q`: seven values per link,
   * `[qx, qy, qz, qw, tx, ty, tz]`, in the order of `robotLinks`.
   *
   * @throws {@link EtendueError} for an unknown robot, or `q` of the wrong length or outside the limits.
   */
  robotLinkPoses(robotId: string, q: Float64Array | readonly number[]): Float64Array;

  /**
   * Observations of `scenario`'s ground truth with `noise`: the ground truth `etendue gt` writes,
   * observed as `etendue calibrate --noise` observes it, so a seed gives the same observations in
   * both. Throws for a scene that poses no calibration problem (one printed target, …).
   */
  observe(scenario: ScenarioSpec | string, noise: ObservationNoise): Observations;

  /** Robot `robotId`'s TCP in its base frame at `q`, and its manipulability (0 at a singularity). */
  robotTcp(robotId: string, q: Float64Array | readonly number[]): RobotTcp;

  /**
   * Joints that put robot `robotId`'s TCP at `baseSe3Tcp` (its base frame), from `seed`: damped
   * least squares. Pass `{ restarts: 0 }` while dragging so the arm moves continuously. A pose
   * it does not reach gives `converged: false` and the seed.
   */
  robotIk(
    robotId: string,
    baseSe3Tcp: Iso3Schema,
    seed: Float64Array | readonly number[],
    options?: IkOptions,
  ): IkAnswer;

  /**
   * Compile and bake a scenario: `world_se3_frame` for every scene frame at every sample.
   * A scenario with no steps bakes to one sample at the robots' `initial_q`. With
   * `derivatives`, every sample also records joint velocities and accelerations.
   *
   * @throws {@link EtendueError}
   */
  bake(scenario: ScenarioSpec | string, options?: { derivatives?: boolean }): BakedScenario;

  /**
   * How every step of a scenario uses the robots' limits: per joint the peak velocity,
   * acceleration and jerk as fractions of the limits, the binding limit, the smallest
   * joint-limit margin and Jacobian singular value, how a `ptp_pose` found its configuration,
   * and warnings (`etendue export --report`).
   *
   * @throws {@link EtendueError}
   */
  motionReport(scenario: ScenarioSpec | string): MotionReport;

  /**
   * The scenario with every `ptp_pose`'s joint configuration (`q`) stored, so that baking it
   * again can never choose another IK branch.
   *
   * @throws {@link EtendueError}
   */
  resolveScenario(scenario: ScenarioSpec | string): ScenarioSpec;

  /**
   * Robot `robotId`'s tool pose (in its base frame) and joints at every capture, as CSV
   * (`capture, t, x, y, z, qx, qy, qz, qw, rx, ry, rz, <joints>`; SI units, rotation as quaternion
   * and rotation vector) or JSON (`captures.schema.json`).
   *
   * @throws {@link EtendueError}
   */
  exportCaptures(scenario: ScenarioSpec | string, robotId: string, format: "csv" | "json"): string;

  /**
   * Run a pose generator — a scenario's `generator`, e.g. `{type: "sphere", robot, look, target,
   * radii_m, theta, phi, …}` — on this scene: every candidate pose (where the sensor would be, the
   * tool pose, the joint configuration, and whether it was kept and why not) and the stop-and-shoot
   * scenario of the kept ones, ordered into a short tour.
   *
   * @throws {@link EtendueError}
   */
  generatePoses(spec: GeneratorSpec | string, dt?: number): GeneratedPoses;

  /**
   * Plan calibration poses: run the generator of `spec`, then choose, from its feasible
   * candidates, the `budget` poses that minimise the predicted **system σ**. That is how far
   * (mm, across the line of sight) the calibrated cell would misplace a point it knows in the
   * robot's base frame. The prediction models a rig hand-eye calibration with the rig refined and
   * exact robot poses, as `etendue scenario plan` does. The picks for a smaller budget are the
   * first picks of a larger one.
   *
   * @throws {@link EtendueError}
   */
  planPoses(spec: GeneratorSpec | string, plan: PlanSpec | string, dt?: number): PlannedPoses;

  /**
   * Robot `robotId`'s timed joint trajectory as CSV: `t`, the capture id on capture samples, then
   * positions, velocities and accelerations of every joint.
   *
   * @throws {@link EtendueError}
   */
  exportTrajectory(scenario: ScenarioSpec | string, robotId: string): string;

  /**
   * Project world points (flat `[x0, y0, z0, x1, …]`, metres) through camera `cameraId`
   * placed at `worldSe3Camera`. Returns flat pixels `[u0, v0, …]`; a point the camera cannot
   * image yields `NaN, NaN`. Points outside the image are returned as projected.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera or a ragged array.
   */
  projectPoints(cameraId: string, worldSe3Camera: Iso3, xyzWorld: Float64Array | readonly number[]): Float64Array;

  /**
   * Back-project pixels (flat `[u0, v0, …]`) of camera `cameraId` to viewing rays, returned
   * as camera-frame points on the `z = 1` plane (flat `[x0, y0, 1, …]`). Inverse intrinsics,
   * sensor and iterative undistortion — calibration-rs's `backproject_pixel`. Use it to draw
   * a camera's true field of view without camera math of your own.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera or an odd-length array.
   */
  backprojectPixels(cameraId: string, uv: Float64Array | readonly number[]): Float64Array;

  /**
   * Extent `[x, y]` in metres of target `targetId`, centred on its origin (for a board:
   * columns along local X, rows along local Y, pattern area without margin), or `undefined`
   * when the geometry does not determine it (a puzzleboard).
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown target.
   */
  targetExtent(targetId: string): [number, number] | undefined;

  /**
   * The surface of target `targetId` as triangles in its frame: the pattern calib-targets prints
   * (chessboard, ChArUco, marker board, PuzzleBoard, the PuzzlePole cylinder) or a plain paper
   * quad. Positions and normals are xyz triples; `dark` is per triangle (ink 1, paper 0).
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown target or an undetermined surface.
   */
  targetMesh(targetId: string): TargetMesh;

  /**
   * Target `targetId`'s feature points (inner corners, with calib-targets' grid labels and ids),
   * in its frame; none for a target calib-targets does not print.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown or invalid target.
   */
  targetPoints(targetId: string): TargetPoint[];

  /**
   * Target `targetId`'s feature points as camera `cameraId` sees them, both placed in the world:
   * flat `[u0, v0, …]`, `NaN, NaN` for a point the camera does not see (behind it, outside the
   * image, or on a side of the target facing away).
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera or target.
   */
  projectTarget(cameraId: string, worldSe3Camera: Iso3, targetId: string, worldSe3Target: Iso3): Float64Array;

  /**
   * Attach the mesh `glb` (a binary glTF's bytes, metres in the frame) to `frame` (`<robot>/<link>`
   * or a part's id), replacing that frame's mesh. `observe`, `generatePoses` and `planPoses` then
   * leave out the target points it hides from a camera (P22a self-occlusion), as the CLI does.
   *
   * @throws {@link EtendueError} `kind: "input"` if the bytes are not a GLB the kernel reads.
   */
  setOccluder(frame: string, glb: Uint8Array): void;

  /** The frames of the attached meshes, in the order `blockedTarget` takes their poses. */
  occluderFrames(): string[];

  /**
   * One flag per target point: `1` where an attached mesh hides a point camera `cameraId` would
   * otherwise see (as `projectTarget`), each mesh's frame at `worldSe3Frames` (in
   * `occluderFrames()` order).
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera or target, or a pose per mesh missing.
   */
  blockedTarget(
    cameraId: string,
    worldSe3Camera: Iso3,
    targetId: string,
    worldSe3Target: Iso3,
    worldSe3Frames: readonly Iso3[],
  ): Uint8Array;

  /**
   * Laser `laserId`'s stripe on target `targetId` as camera `cameraId` sees it, all placed in the
   * world: flat `[u0, v0, …]` along the stripe (1 mm apart on the target), `NaN, NaN` where the
   * camera does not see it or the stripe breaks. Empty if the laser misses the target.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera, laser or target.
   */
  laserStripe(
    cameraId: string,
    worldSe3Camera: Iso3,
    laserId: string,
    worldSe3Laser: Iso3,
    targetId: string,
    worldSe3Target: Iso3,
  ): Float64Array;

  /**
   * The mirror-footprint glare criterion of camera `cameraId` (at its projection frame, as baked)
   * on target `targetId` under light `lightId` (an annulus or an area light), each at its world
   * pose: where the camera sees the light mirrored in the target's cover, whether an edge of the
   * light crosses the pattern, and the contrast the veil leaves. Geometric, on a clear cover; it
   * ignores interreflections and lens flare. With `frames` (every frame's world pose), the walls
   * of the kept enclosure solve (`solveCell`) enter the contrast tier when it is the scene's there:
   * the light they return to the target and the veil they mirror in its cover.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown id, another kind of light or a
   * target that is not planar.
   */
  mirrorGlare(
    cameraId: string,
    worldSe3Camera: Iso3,
    targetId: string,
    worldSe3Target: Iso3,
    lightId: string,
    worldSe3Light: Iso3,
    options?: GlareOptions,
    frames?: Frames | string,
  ): Glare;

  /**
   * Solve the scene's first enclosure (P30): the radiosity of its matte walls lit by its `area`
   * strips, at `frames` (the enclosure's and every light's world pose), each axis cut into
   * `divisions` patches (16, G28.2's reference, when absent), and keep it on the session. A set-up
   * equal to the kept one is not solved again (`cached`). `null` for a scene without an enclosure.
   * Nothing in the cell shades the walls (an upper bound for a furnished cell).
   *
   * @throws {@link EtendueError} `kind: "input"` for a frame without a pose or a box the solver refuses.
   */
  solveCell(frames: Frames | string, divisions?: number): CellSolve | null;

  /**
   * The light field at `frames` (every frame's world pose): per camera and planar target the
   * target's irradiance (direct, from the walls, ambient), the veil mirrored in its cover (the
   * strips', the walls', the ambient light's), the print's white and black toward the camera, the
   * contrast with the veil. The walls count when the kept solve (`solveCell`) is the scene's at
   * these frames (`cell.state === "solved"`).
   *
   * @throws {@link EtendueError} `kind: "input"` for a frame without a pose.
   */
  lightField(frames: Frames | string, options?: LightFieldOptions): LightFieldView;

  /** The kept solve's walls patch by patch, for drawing; `null` before a solve. */
  cellPatches(): CellPatches | null;

  /**
   * The strips' and the walls' irradiance at world points (`[x, y, z, nx, ny, nz]` each, W/m²):
   * `[direct, walls]` per point, or `undefined` when the kept solve is not the scene's at
   * `frames`. A point outside the box takes nothing.
   *
   * @throws {@link EtendueError} `kind: "input"` for a frame without a pose or a length not a multiple of 6.
   */
  cellIrradiance(frames: Frames | string, points: Float64Array | readonly number[]): Float64Array | undefined;

  /**
   * The image blur of camera `cameraId` (at its projection frame, as baked) over its image of
   * target `targetId`'s plane (a flat target, at its world pose), on an `nx × ny` grid of pixels:
   * what a render with `settings` would blur, without rendering (P29). See {@link BlurField}.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera or target, a target that is
   * not flat, 0 or more than 512 × 512 nodes, or settings that give no or invalid blur optics.
   */
  blurField(
    cameraId: string,
    worldSe3Camera: Iso3,
    targetId: string,
    worldSe3Target: Iso3,
    settings: BlurPreview,
    nx: number,
    ny: number,
  ): BlurField;

  /**
   * The blur at pixel `(u, v)` of camera `cameraId` on target `targetId`'s plane, as `blurField`
   * gives it at a node, with the kernel's outline. Arguments as `blurField`.
   *
   * @throws {@link EtendueError} as `blurField`.
   */
  blurKernel(
    cameraId: string,
    worldSe3Camera: Iso3,
    targetId: string,
    worldSe3Target: Iso3,
    settings: BlurPreview,
    u: number,
    v: number,
  ): BlurKernel;

  /**
   * Where camera `cameraId`'s plane of best focus crosses target `targetId`'s plane (unbounded),
   * as the camera images it: 33 pixels `[u0, v0, u1, v1, …]` from one edge of the image to the
   * other (a distorting model's curve followed). Empty when the line does not cross the image in
   * front of the camera. The defocus vanishes along it. Arguments as `blurField`.
   *
   * @throws {@link EtendueError} as `blurField`.
   */
  blurFocusLine(
    cameraId: string,
    worldSe3Camera: Iso3,
    targetId: string,
    worldSe3Target: Iso3,
    settings: BlurPreview,
  ): Float64Array;

  /**
   * The canonical render camera of camera `cameraId` and its remap LUT (etendue ADR 0004):
   * render the canonical pinhole, then sample it at `lut[pixel]` for each target pixel to get
   * the target camera's image — distortion, skew and Scheimpflug geometry included.
   *
   * @throws {@link EtendueError} `kind: "input"` for an unknown camera or a bad spec.
   */
  remap(cameraId: string, spec: CanonicalSpec | undefined, pixelCentre: PixelCentre): Remap;

  /** Release the wasm memory. */
  free(): void;
  [Symbol.dispose](): void;
}

/** World poses by frame name. */
export type Frames = Record<string, Iso3>;

/** What `solveCell` reports. */
export interface CellSolve {
  /** The enclosure solved (the scene's first). */
  enclosure: string;
  /** Its strips (the scene's `area` lights). */
  strips: string[];
  /** The lights its walls do not bounce. */
  left_out: string[];
  divisions: [number, number, number];
  patches: number;
  /** Jacobi sweeps. */
  iterations: number;
  /** The bound on the relative error it stopped at. */
  error_bound: number;
  /** The walls' mean radiance, W/(m²·sr). */
  mean_radiance: number;
  /** The set-up was the one kept: nothing was computed. */
  cached: boolean;
}

/** How finely `lightField` samples (each optional). */
export interface LightFieldOptions {
  /** Points per side of the lattice over a pattern where the walls' irradiance is exact (5). */
  lattice?: number;
  /** Columns of the image grid the veil and the print are sampled on (32). */
  grid_cols?: number;
}

/** A quantity's minimum, median and maximum over the samples. */
export interface Spread {
  min: number;
  median: number;
  max: number;
}

/** One camera's light field on one planar target. */
export interface LightField {
  camera: string;
  target: string;
  /** The print's contrast without a veil (the cover's transfer included). */
  contrast_unveiled: number;
  /** `null` when the camera does not see the pattern. */
  view: {
    /** Image cells that see the pattern. */
    samples: number;
    /** W/m², over the lattice points in view (`points`; 0: over the image cells instead). */
    irradiance: { points: number; direct: Spread; walls: Spread; ambient: number; total: Spread };
    /** The radiance mirrored in the cover toward the camera, W/(m²·sr). */
    veil: { strips: Spread; walls: Spread; ambient: Spread; total: Spread };
    /** The print's white and black toward the camera through its cover, W/(m²·sr), without the veil. */
    white: Spread;
    black: Spread;
    /** `(L_w + L_m)/(L_b + L_m)`. */
    contrast: Spread;
  } | null;
}

/** The light field at a pose. */
export interface LightFieldView {
  /** Whether the walls are counted. */
  cell: { state: "none" } | { state: "solved"; enclosure: string } | { state: "unsolved"; enclosure: string };
  /** The enclosure whose walls are counted. */
  enclosure: string | null;
  /** Lights not counted at all, and lights counted directly but not bounced by the walls. */
  left_out: { lights: string[]; unbounced: string[] };
  views: LightField[];
}

/** The kept solve's walls: per face, `divisions[0] × divisions[1]` patches along its in-plane axes. */
export interface CellPatches {
  enclosure: string;
  size_m: [number, number, number];
  faces: {
    face: "x_min" | "x_max" | "y_min" | "y_max" | "floor" | "ceiling";
    /** Along `u` and `v`: of x, y, z the two axes the face is not square to, in that order. */
    divisions: [number, number];
    /** W/(m²·sr), row by row (`v` then `u`); 0 on an open face. */
    radiance: number[];
  }[];
}

/** How finely `mirrorGlare` samples, and its tiers' thresholds (each optional). */
export interface GlareOptions {
  /** Samples of the image border per side, for the footprint polygon (16). */
  border_samples?: number;
  /** Columns of the image grid the veil is sampled on (64). */
  grid_cols?: number;
  /** The irradiance every this many grid cells, interpolated between (4). */
  irradiance_stride?: number;
  /** Return the sampled veil per grid cell. */
  keep_grid?: boolean;
  criteria?: {
    /** Tier 2: the veil's largest change across one pitch, relative to the veiled white (0.05). */
    max_gradient?: number;
    /** Tier 3: the lowest contrast allowed in view (2). */
    min_contrast?: number;
  };
}

/** The tiers a view passes. */
export interface GlareTiers {
  /** 1: the light is not mirrored in view. */
  dark_field: boolean;
  /** 2: dark field, or a veil with no edge across the pattern. */
  edge_free: boolean;
  /** 3: the contrast with the veil is at least the criterion's. */
  contrast: boolean;
}

/** The glare criterion of one camera at one pose, on one target under one light. */
export interface Glare {
  /** A reflection is possible: the camera sees the cover, its mirrored pupil above the light. */
  reflects: boolean;
  /** Area of the pattern in view (m²). */
  visible_area_m2: number;
  /** Area of the mirror footprint on the light's plane (m²). */
  footprint_area_m2: number;
  /** Tier 1: the footprint's share of its area on the light. */
  overlap_fraction: number;
  /** The share of the pattern in view (image area) under the veil. */
  veiled_fraction: number;
  /** An annulus: the footprint's nearest and farthest distance from its axis (m). */
  radius_range_m: [number, number] | null;
  /** Azimuths of the light the footprint covers (degrees from its +x, counter-clockwise). */
  azimuth_deg: [number, number] | null;
  /** Tier 2: a hard edge of the light crosses the footprint. */
  hard_edge: boolean;
  /** Tier 2: the veil's largest change across one pitch, relative to the veiled white. */
  max_gradient: number;
  /** Tier 3: the lowest contrast `(L_w + L_m)/(L_b + L_m)` in view; `null` with no pattern in view. */
  contrast_min: number | null;
  contrast_median: number | null;
  /** The print's contrast without the veil (the cover's transfer included). */
  contrast_unveiled: number;
  tiers: GlareTiers;
  /** The footprint on the light's plane, world points (m). */
  footprint: [number, number, number][];
  /** Its share of the light, as convex pieces, world points (m). */
  overlap: [number, number, number][][];
  /**
   * With `keep_grid`: per image cell, row by row, `255` where the cell does not see the pattern,
   * else the veil's share of the white `L_m/(L_w + L_m)` in 254ths.
   */
  grid?: { cols: number; rows: number; veil: number[] };
}

/**
 * What a blur preview takes beyond the scene: the photometric document's values for the camera.
 */
export interface BlurPreview {
  /** The wavelength the scene is lit at (the photometric document's `wavelength_nm`), nm. */
  wavelength_nm: number;
  /** The camera's entry of the photometric document's `blur` map. */
  blur: {
    /**
     * The optics of the blur (lens, focus from the image-plane datum, physical tilt, pitch). By
     * default the camera's own: its scene's, else `optics` below. Given, the camera's pixel pitch.
     */
    optics?: OpticsSpec | null;
    /** The blur floor beyond defocus and diffraction, σ px (0). */
    floor_sigma_px?: number;
    /** The render's reach beyond the frame, px (absent: 32, or the blur's reach); the preview ignores it. */
    margin_px?: number;
  };
  /** The camera's optics when its scene gives none (the photometric document's `optics.<camera>`). */
  optics?: OpticsSpec | null;
}

/**
 * A camera's blur over its image of a plane. Node `(i, j)` is pixel
 * `(i · (width − 1) / (nx − 1), j · (height − 1) / (ny − 1))` (the centre for a count of 1; pixel
 * centres at integers).
 */
export interface BlurField {
  nx: number;
  ny: number;
  /** The image, px. */
  width: number;
  height: number;
  /**
   * The σ of the blur's isotropic Gaussian part (diffraction's best fit and the floor, without the
   * pixel), px: the whole PSF is each node's defocus footprint convolved with it.
   */
  gaussian_sigma_px: number;
  /**
   * 6 values per node, row by row (`j`, then `i`): `[sxx, sxy, syy, dx, dy, flags]`. `sxx, sxy,
   * syy` (px²): the defocus footprint's covariance; `dx, dy` (px): its centroid minus the pixel.
   * Both of the point the pixel's ray meets on the target's (unbounded) plane, the pupil filled as
   * a Lambertian surface fills it, as the render blurs the target's paper. `flags`: 3 on the
   * target's paper, 1 elsewhere on the plane, 0 where the pixel does not see the plane in front of
   * the camera or the point forms no image (the five values are NaN). The whole PSF's σ is
   * `√((sxx + syy)/2 + gaussian_sigma_px²)`; a detector also sees the pixel's 1/12 px².
   */
  nodes: Float64Array;
}

/** The blur at one pixel. */
export interface BlurKernel {
  pixel: [number, number];
  /** As {@link BlurField.gaussian_sigma_px}. */
  gaussian_sigma_px: number;
  /** The defocus PSF, or `null` where the pixel does not see the plane. */
  psf: {
    /** The point the pixel sees on the plane, world (m). */
    point_world_m: [number, number, number];
    /** Whether it lies on the target's paper. */
    on_target: boolean;
    /** The defocus footprint's covariance `[xx, xy, yy]`, px². */
    covariance_px2: [number, number, number];
    /** Its centroid minus the pixel, px. */
    centroid_px: [number, number];
    /** The part of the centroid's offset the pupil's uneven fill gives (a density ramp toward it), px. */
    fill_px: [number, number];
    /** `√(tr Σ / 2 + gaussian_sigma_px²)`, px. */
    sigma_px: number;
    /** The rim of the kernel's footprint (the projective disc), 64 points around it, offsets from the pixel, px. */
    outline_px: [number, number][];
  } | null;
}
