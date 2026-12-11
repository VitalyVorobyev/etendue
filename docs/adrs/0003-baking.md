# ADR 0003: Kinematics Runs Once, in Rust — Baked Scenarios

- Status: Accepted
- Date: 2026-09-26 (accepted 2026-09-26)

## Context

Three consumers need robot link poses:

- the Rust ground-truth / dataset path (`etendue-synth`);
- the web viewer (scenario playback);
- the Blender render script.

If each one ran its own forward kinematics, there would be three
implementations in three languages, and they would drift. For ground truth,
drift means silent errors.

Off-the-shelf Rust kinematics is ruled out. `k` (openrr) 0.32 requires
nalgebra ^0.30, which conflicts with the 0.34 hard pin, and it was last
released in 2024.

## Decision

- **FK and IK exist only in `etendue-kinematics`.**
  - FK is a custom serial-chain implementation on nalgebra 0.34 over `urdf-rs`
    0.10. It supports revolute, prismatic, and fixed joints, with `origin` and
    `axis`.
  - IK is damped least squares. Analytic OPW IK sits behind the `opw` feature.
- **`etendue bake scene.json scenario.json -o baked.json`** compiles a scenario
  into a `BakedScenario`, sampled at a fixed `dt`:

  ```json
  {
    "version": 1,
    "dt": 0.01,
    "frames": ["world", "robot0/base_link", "robot0/shoulder_link", "...", "rig0", "cam0"],
    "samples": [
      {
        "t": 0.0,
        "world_se3_frame": [ { "rotation": [0,0,0,1], "translation": [0,0,0] }, "..." ],
        "capture": null
      },
      { "t": 1.23, "world_se3_frame": [ "..." ], "capture": { "id": "cap_000" } }
    ]
  }
  ```

  - `world_se3_frame` is index-aligned with `frames`.
  - Every frame in the tree appears in every sample. v1 does not elide static
    frames.
  - Samples may also record joint positions per robot, for display only.
  - The exact field set is fixed by `etendue-scene` in P1-1 and published as
    JSON Schema.
- **Motion model, v1:**
  - Steps are `ptp{q}`, `ptp{base_se3_tool}`, and `lin{base_se3_tool}`.
  - Joints follow trapezoidal profiles under the per-joint velocity and
    acceleration limits from `robot.json`.
  - Capture is **stop-and-shoot only**: a capture sample has zero joint
    velocity.
  - Motion blur and rolling shutter are deferred.
  - *Amended 2026-10-17 (P7-2): motion model v2.*
    - Profiles are jerk-limited and time-optimal: a 1-DoF Ruckig profile
      (the `rsruckig` crate) of a path parameter `s ∈ [0, 1]`. For PTP,
      `q = q₀ + s Δq` with the limits of `s` the tightest of `limit_i / |Δq_i|`
      — a straight line in joint space, which is Ruckig's phase
      synchronisation without its fallback to time synchronisation. For LIN,
      the limits of `s` follow from the joint splines' exact bounds on the
      first three derivatives. A joint without `max_jerk` gets the
      trapezoid.
    - Captures have zero velocity, acceleration and jerk.
    - `ptp_pose` may store the joint configuration `q` it goes to; the
      compiler checks that `q` reaches the pose (1e-6 m / rad) and uses it
      without IK, so a bake can never switch to another IK branch.
      `resolve` stores them all.
    - A bake may record joint velocities and accelerations
      (`joint_velocities`, `joint_accelerations`). A motion report
      (`motion_report.schema.json`) gives each step's limit use, joint-limit
      margin, smallest Jacobian singular value, IK source, and warnings.
    - Gate G1.4 (`docs/measurements/g1_4_motion.md`) checks the limits,
      captures at rest, and straight PTP on every library robot.
- *Amended 2026-12-11 (P24d): recorded poses.* A real cell's robot is in no
  library, so its replay (`etendue real replay`) has no robot model to bake.
  - Its baked scenario is built from the recorded robot poses instead of a
    scenario: one stop-and-shoot capture per recorded view. Two scene frames
    stand for the robot: `base`, and `tcp` (a free frame, child of `base`).
    In capture `k`, `tcp` is posed by the recorded `base_se3_tcp`, and
    everything mounted below it moves with it. Every other frame follows the
    scene's own mounts (`FrameGraph::resolve`). No FK or IK runs.
  - The format does not change: a baked scenario already carries any frame's
    pose per sample, and its `robots` list is empty.
  - Which frames are the robot is not in the baked file. The ground-truth
    emitter takes them as an argument (`etendue_synth::dataset::RecordedRobot`),
    which sets the hand-eye topology and `base_se3_tcp` the way a robot model
    would. `etendue gt` never passes one, so its output is unchanged.
- **Consumers only apply transforms.** The web `FrameTreeRuntime`, the Blender
  script, and the dataset exporter read `world_se3_frame` and never compute a
  pose from joint values.
  - There is no FK in TypeScript or Python.
  - Interactive web editing gets fresh poses by calling `bake` through
    `@etendue/wasm` (P2-1), which is the same Rust code.

## Consequences

- There is one kinematics implementation. It is tested against a
  Pinocchio-generated fixture (G1.1) and FK∘IK round trips (G1.2).
- Any scene or scenario change requires a re-bake. Baking is cheap: it is FK
  per sample.
- Baked files grow as frames × samples × 7 doubles. For example, 30 frames ×
  2000 samples is about 8 MB of JSON. A binary encoding or static-frame elision
  is a later, measured decision.
- Because the capture flag lives in the baked file, the renderer and the
  ground-truth exporter agree by construction on which sample is image *k*.

## Alternatives considered

- **FK in TypeScript** (e.g. a URDF loader with its own joint math). Rejected
  as a second implementation that would drift, and not usable from Blender or
  Rust.
- **Blender armatures / IK.** Rejected for the same reason, and because it
  would make Blender a source of truth rather than a renderer.
- **`k` crate.** Excluded by the nalgebra hard pin (F4).

## References

- `docs/pivot/PLAN.md` §4 (ADR-0003), P1-3 to P1-6, gates G1.1–G1.2
- [ADR 0002](0002-frame-tree.md) (frame names used in `frames`)
