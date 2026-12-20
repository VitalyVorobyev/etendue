// Gate G0.1, wasm side (docs/pivot/PLAN.md P0-3): run the wasm build of
// etendue-wasm under Node and dump the inputs and outputs as IEEE-754 bit
// patterns, for `examples/g01_verify.rs` to compare against the native build.
//
//   node crates/etendue-wasm/scripts/build-npm.mjs
//   node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
//   cargo run -p etendue-wasm --example g01_verify -- target/g01.json
//
// It runs the published npm package (`pkg/`, the raw wasm-bindgen module) on
// the scene examples/eye_in_hand_ur5e, loaded with its UR5e model as the
// studio does; both of its cameras are probed.

import { readFileSync } from "node:fs";

import * as wasm from "../../pkg/etendue_wasm.js";
import { headFixture, ringFixture } from "./head_fixture.mjs";

wasm.initSync({ module: readFileSync(new URL("../../pkg/etendue_wasm_bg.wasm", import.meta.url)) });
const root = new URL("../../../../", import.meta.url);
const read = (path) => readFileSync(new URL(path, root), "utf8");

const scene = read("examples/eye_in_hand_ur5e/scene.json");
const robots = JSON.stringify([
  {
    id: "ur5e",
    manifest: JSON.parse(read("assets/robots/ur5e/robot.json")),
    urdf: read("assets/robots/ur5e/robot.urdf"),
  },
]);
const session = new wasm.EtendueScene(scene, robots);

const view = new DataView(new ArrayBuffer(8));
const hex = (x) => {
  view.setFloat64(0, x);
  return view.getBigUint64(0).toString(16).padStart(16, "0");
};

// Camera pose: 0.5 m above the world origin, tilted 20° about world X so the
// optical axis is not axis-aligned. Wire order [qx, qy, qz, qw, tx, ty, tz].
const half = (20 * Math.PI) / 180 / 2;
const worldSe3Camera = [Math.sin(half), 0, 0, Math.cos(half), 0, 0, 0.5];

// A deterministic 9×9×9 lattice filling a 0.4 m cube in front of the camera,
// plus the camera centre (must be NaN).
const pose = { q: worldSe3Camera.slice(0, 4), t: worldSe3Camera.slice(4) };
const rotate = ([x, y, z]) => {
  const [qx, qy, qz, qw] = pose.q;
  // v' = v + 2w(q×v) + 2 q×(q×v)
  const cx = qy * z - qz * y,
    cy = qz * x - qx * z,
    cz = qx * y - qy * x;
  const dx = qy * cz - qz * cy,
    dy = qz * cx - qx * cz,
    dz = qx * cy - qy * cx;
  return [x + 2 * (qw * cx + dx), y + 2 * (qw * cy + dy), z + 2 * (qw * cz + dz)];
};
const xyz = [];
const n = 9;
for (let i = 0; i < n; i++) {
  for (let j = 0; j < n; j++) {
    for (let k = 0; k < n; k++) {
      const local = [-0.2 + (0.4 * i) / (n - 1), -0.2 + (0.4 * j) / (n - 1), 0.2 + (0.4 * k) / (n - 1)];
      const [x, y, z] = rotate(local);
      xyz.push(x + pose.t[0], y + pose.t[1], z + pose.t[2]);
    }
  }
}
xyz.push(...pose.t);

const cameras = ["cam_left", "cam_right"];
const uv = cameras.map((id) =>
  Array.from(session.projectPoints(id, new Float64Array(worldSe3Camera), new Float64Array(xyz)), hex),
);

// ADR 0008: cam_left with physical optics (a tilted sensor, a thick lens with its pupil off H).
// deriveOptics gives its params; the session works in its projection frame.
const optics = {
  sensor: { pixel_pitch_m: 4.8e-6 },
  lens: { focal_length_m: 0.012, f_number: 5.6, principal_gap_m: 0.004, entrance_pupil_m: 0.003 },
  focus_distance_m: 0.5,
  tilt_rad: [0.02, 0.0],
};
const opticsDoc = JSON.parse(scene);
const left = opticsDoc.cameras.find((c) => c.id === "cam_left");
const opticsParams = JSON.stringify(left.params);
const derived = wasm.deriveOptics(JSON.stringify(optics), opticsParams);
left.params = JSON.parse(derived).params;
left.optics = optics;
const opticsScene = JSON.stringify(opticsDoc);
const physical = new wasm.EtendueScene(opticsScene, robots);
const uvOptics = Array.from(
  physical.projectPoints("cam_left", new Float64Array(worldSe3Camera), new Float64Array(xyz)),
  hex,
);
const mech = Array.from(physical.mechSe3Projection("cam_left"), hex);
physical.free();

// A triangulation head (P10): its map, section, Scheimpflug setting and a square-sensor optimum.
const headDesign = JSON.stringify(headFixture(root));
const headMap = Array.from(wasm.headMap(headDesign, undefined, 16, 12), hex);
const headSection = wasm.headSection(headDesign, JSON.stringify({ probes: [0.25, 0.32, 0.4], blur_limit_px: 2 }));
const headScheimpflug = wasm.headScheimpflug(headDesign);
const headSearch = JSON.stringify({ grid: [9, 9], f_number_range: [2, 16], tilt_free: false });
const headOptimum = wasm.headOptimise(headDesign, headSearch);
// P22b: its stripe radiometry, with the library's IMX174 (its QE curve at 660 nm), and the summary.
const { peak_qe, qe_curve, well_depth_e, read_noise_e, dark_current_e_per_s } = JSON.parse(
  read("examples/library/sensors/imx174.json"),
).sensor;
const stripeSpec = JSON.stringify({
  exposure_s: 1e-4,
  reflectance: 0.4,
  sensor: { peak_qe, qe_curve, well_depth_e, read_noise_e, dark_current_e_per_s },
});
const stripeMap = Array.from(wasm.headStripeMap(headDesign, undefined, 16, 12, stripeSpec), hex);
const stripeSummary = wasm.headStripeSummary(headDesign, undefined, 16, 12, stripeSpec, 20);

// Gate G12.1 (P12): the UR5e's link poses at 1000 seeded joint vectors within ±0.9 of each
// joint's range, and its TCP and an IK answer from a nearby seed.
const lcg = (() => {
  let state = 0x2545f491n;
  return () => {
    state = (state * 6364136223846793005n + 1442695040888963407n) & 0xffffffffffffffffn;
    return Number(state >> 11n) / 2 ** 53;
  };
})();
const limits = JSON.parse(read("assets/robots/ur5e/robot.json")).joints.map((j) => [j.lower, j.upper]);
const fkQ = [];
const fkPoses = [];
for (let i = 0; i < 1000; i++) {
  const q = limits.map(([lo, hi]) => 0.9 * (lo + (hi - lo) * lcg()) + 0.05 * (lo + hi));
  fkQ.push(...q);
  fkPoses.push(...session.robotLinkPoses("ur5e", new Float64Array(q)));
}
const ikSeed = [0.1, -1.2, 1.4, -1.8, -1.5, 0.3];
const ikTcp = session.robotTcp("ur5e", new Float64Array([0.3, -1.0, 1.2, -1.6, -1.4, 0.5]));
const ikAnswer = session.robotIk(
  "ur5e",
  JSON.stringify(JSON.parse(ikTcp).base_se3_tcp),
  new Float64Array(ikSeed),
  JSON.stringify({ restarts: 0 }),
);

// P29 step 3a: cam_left's blur on the board's plane, the board 0.3 m in front of it, turned 0.3 rad
// about x and moved 0.15 m along x (so part of the image sees the plane beyond the board), with
// thick-lens optics of a tilted sensor from the settings (the scene gives the camera none).
const blurHalf = (Math.PI + 0.3) / 2;
const blurCamera = [0, 0, 0, 1, 0, 0, 0];
const blurTarget = [Math.sin(blurHalf), 0, 0, Math.cos(blurHalf), 0.15, 0, 0.3];
const blurSettings = JSON.stringify({
  wavelength_nm: 550,
  blur: { floor_sigma_px: 0.2 },
  optics: {
    sensor: { pixel_pitch_m: 4.8e-6 },
    lens: { focal_length_m: 0.011, f_number: 2.8, principal_gap_m: 0.002, entrance_pupil_m: 0.003 },
    focus_distance_m: 0.3,
    tilt_rad: [0.02, -0.01],
  },
});
const blurArgs = ["cam_left", new Float64Array(blurCamera), "board", new Float64Array(blurTarget), blurSettings];
const blurField = Array.from(session.blurField(...blurArgs, 40, 32), hex);
const blurPixels = [
  [640, 512],
  [1000.25, 900.5],
  [10, 20],
];
const blurKernels = blurPixels.map(([u, v]) => session.blurKernel(...blurArgs, u, v));
const blurFocusLine = Array.from(session.blurFocusLine(...blurArgs), hex);

session.free();

// P30 step 1: the white cell at its first capture: its enclosure solved on 8 patches a side, the
// light field of its camera on its card, the walls' patches, the glare criterion with the walls,
// and the strips' and walls' irradiance at two points in the cell.
const white = new wasm.EtendueScene(read("examples/white_cell_ur5e/scene.json"), robots);
const whiteBaked = JSON.parse(white.bake(read("examples/white_cell_ur5e/scenario.json"), false));
const whiteSample = whiteBaked.samples.find((s) => s.capture);
const whitePoses = Object.fromEntries(whiteBaked.frames.map((f, i) => [f, whiteSample.world_se3_frame[i]]));
const whiteFrames = JSON.stringify(whitePoses);
const whiteWire = ({ rotation: q, translation: t }) => new Float64Array([...q, ...t]);
const whitePoints = [0.3, 0.1, 0.3, 0, 0, 1, 0.1, 0.25, 0.5, 1, 0, 0];
const lightField = {
  frames: whiteFrames,
  solve: white.solveCell(whiteFrames, 8),
  field: white.lightField(whiteFrames, "{}"),
  patches: white.cellPatches(),
  glare: white.mirrorGlare(
    "cam",
    whiteWire(whitePoses.cam),
    "card",
    whiteWire(whitePoses.card),
    "strip_x_min",
    whiteWire(whitePoses.strip_x_min),
    "{}",
    whiteFrames,
  ),
  points: whitePoints.map(hex),
  irradiance: Array.from(white.cellIrradiance(whiteFrames, new Float64Array(whitePoints)), hex),
};
white.free();

// A ring of heads (P11): its coverage counts.
const ring = ringFixture(root);
const rigLayout = JSON.stringify(ring.layout);
const rigGrid = JSON.stringify({ ...ring.box, n: [20, 20, 16] });
const rigCriteria = JSON.stringify({ max_blur_px: 3 });
const rigCoverage = Array.from(wasm.rigCoverage(rigLayout, rigGrid, rigCriteria));
const rigSharpness = wasm.rigSharpness(rigLayout, rigCriteria);

// P13: noisy observations of a three-camera laser rig's ground truth (every noise term on).
const observeScene = read("examples/rig3_laser_ur5e/scene.json");
const observeScenario = read("examples/rig3_laser_ur5e/scenario.json");
const observeNoise = JSON.stringify({
  pixel_sigma_px: 0.5,
  outlier_fraction: 0.02,
  outlier_sigma_px: 20,
  dropout_fraction: 0.05,
  laser_sigma_px: 0.3,
  robot_rot_sigma_rad: 1e-4,
  robot_trans_sigma_m: 1e-4,
  seed: 7,
});
const observations = new wasm.EtendueScene(observeScene, robots).observe(observeScenario, observeNoise);

// A laser line under a clear cover: the same rig over a covered target, its stripes scattered on
// the pattern and seen through the glass (the refraction of `etendue_core::laser::cover`).
const coveredScene = (() => {
  const s = JSON.parse(observeScene);
  s.targets[0].surface = {
    white_reflectance: 0.8,
    black_reflectance: 0.05,
    cover: { thickness_m: 0.00155, refractive_index: 1.5, finish: { type: "clear" } },
  };
  return JSON.stringify(s);
})();
const coveredObservations = new wasm.EtendueScene(coveredScene, robots).observe(observeScenario, observeNoise);

// P22a: the same observations of the eye-in-hand example with a slab in the world hiding part of
// the board (a GLB built here: the robot meshes are not in CI).
function boxGlb([x0, y0, z0], [x1, y1, z1]) {
  const c = (i) => [i & 1 ? x1 : x0, i & 2 ? y1 : y0, i & 4 ? z1 : z0];
  const quads = [
    [0, 1, 3, 2],
    [4, 6, 7, 5],
    [0, 4, 5, 1],
    [2, 3, 7, 6],
    [0, 2, 6, 4],
    [1, 5, 7, 3],
  ];
  const positions = new Float32Array(quads.flatMap(([a, b, d, e]) => [a, b, d, a, d, e].flatMap(c)));
  const json = new TextEncoder().encode(
    JSON.stringify({
      asset: { version: "2.0" },
      scenes: [{ nodes: [0] }],
      nodes: [{ mesh: 0 }],
      meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }],
      accessors: [{ bufferView: 0, componentType: 5126, count: positions.length / 3, type: "VEC3" }],
      bufferViews: [{ buffer: 0, byteLength: positions.byteLength }],
      buffers: [{ byteLength: positions.byteLength }],
    }),
  );
  const pad = (n) => 4 * Math.ceil(n / 4);
  const jl = pad(json.length);
  const out = new Uint8Array(12 + 8 + jl + 8 + positions.byteLength);
  const dv = new DataView(out.buffer);
  dv.setUint32(0, 0x46546c67, true);
  dv.setUint32(4, 2, true);
  dv.setUint32(8, out.length, true);
  dv.setUint32(12, jl, true);
  dv.setUint32(16, 0x4e4f534a, true);
  out.fill(0x20, 20, 20 + jl);
  out.set(json, 20);
  dv.setUint32(20 + jl, positions.byteLength, true);
  dv.setUint32(24 + jl, 0x004e4942, true);
  out.set(new Uint8Array(positions.buffer), 28 + jl);
  return out;
}
const slab = boxGlb([0.45, 0.0, 0.05], [0.6, 0.3, 0.06]);
const occludedScenario = read("examples/eye_in_hand_ur5e/scenario.json");
const occludedSession = new wasm.EtendueScene(scene, robots);
occludedSession.setOccluder("world", slab);
const occludedObservations = occludedSession.observe(occludedScenario, observeNoise);
occludedSession.free();

process.stdout.write(
  JSON.stringify({
    gate: "G0.1",
    cameras,
    world_se3_camera: worldSe3Camera.map(hex),
    xyz: xyz.map(hex),
    uv,
    optics: {
      spec: JSON.stringify(optics),
      params: opticsParams,
      derived,
      scene: opticsScene,
      uv: uvOptics,
      mech_se3_projection: mech,
    },
    head: {
      design: headDesign,
      map: headMap,
      section: headSection,
      scheimpflug: headScheimpflug,
      search: headSearch,
      optimum: headOptimum,
      stripe_spec: stripeSpec,
      stripe_map: stripeMap,
      stripe_summary: stripeSummary,
    },
    rig: { layout: rigLayout, grid: rigGrid, criteria: rigCriteria, coverage: rigCoverage, sharpness: rigSharpness },
    robot: {
      q: fkQ.map(hex),
      link_poses: fkPoses.map(hex),
      ik_seed: ikSeed.map(hex),
      tcp: ikTcp,
      ik: ikAnswer,
    },
    blur: {
      world_se3_camera: blurCamera.map(hex),
      world_se3_target: blurTarget.map(hex),
      settings: blurSettings,
      field: blurField,
      pixels: blurPixels.flat().map(hex),
      kernels: blurKernels,
      focus_line: blurFocusLine,
    },
    light_field: lightField,
    observe: { scene: observeScene, scenario: observeScenario, noise: observeNoise, observations },
    covered: { scene: coveredScene, observations: coveredObservations },
    occluded: {
      scenario: occludedScenario,
      noise: observeNoise,
      glb: Array.from(slab),
      observations: occludedObservations,
    },
  }) + "\n",
);
