# etendue — Claude Code context

etendue designs and simulates camera and laser-triangulation cells for robot calibration: optics,
rigs, robot motion, synthetic data with ground truth, calibration through calibration-rs, pose
planning, and the twin of a real calibration. Rust workspace + a Tauri/React studio + an mdBook.

## Commands

`CONTRIBUTING.md` holds the build and the full check list; `docs/measurements/README.md` holds
every gate's command. The everyday ones:

```bash
cargo build --workspace
cargo test --workspace --locked
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo xtask check-layering && cargo xtask check-file-size && cargo xtask check-wording && cargo xtask emit-schemas --check
cargo clippy -p etendue-wasm --target wasm32-unknown-unknown -- -D warnings
node crates/etendue-wasm/scripts/build-npm.mjs        # @etendue/wasm → crates/etendue-wasm/pkg (web/ needs it)
cd web && bun install && bun run generate:types        # TS types from schemas/
ETENDUE_WRITE_SCHEMAS=1 cargo test -p etendue-cli --test schemas   # calibration_run / kept_runs schemas
cargo run -p etendue-cli -- <command>                  # the CLI is `etendue`; the desktop binary is `etendue-studio`
```

Do NOT run `bun run dev`, `desktop:dev`, `cargo app` or `cargo app-release` non-interactively;
they block.

### Feature matrix

`--all-features` is run **per crate** (`cargo test -p <crate> --all-features`), never
across the whole workspace.

| Crate | Features | Notes |
|---|---|---|
| `etendue-optics` | `serde` | the lens and blur model (ADR 0012), a leaf on nalgebra and libm only; `serde` = derives on every public data type, with nalgebra's serde (etendue-core turns it on) |
| `etendue-radiometry` | `serde` | light transport and readout (ADR 0013), a leaf on nalgebra and libm only, as `etendue-optics`; `serde` = the derives etendue-core's documents use (etendue-core turns it on) |
| `etendue-core` | none | the head optimiser runs on an in-tree deterministic Nelder–Mead (`solver::nelder_mead`), no `getrandom` (G9.3) |
| `etendue-scene` | `schemars` | JSON Schema derives (xtask enables it to emit `schemas/`) |
| `etendue-kinematics` | `opw` | analytic OPW IK via `rs-opw-kinematics` (`default-features = false`) |
| `etendue-synth` | `images`, `schemars`, `blur-reference` | canonical camera, remap LUT, GT, dataset, render jobs, pose generator, a real calibration's twin (P20b); `images` = EXR ingest + PNG + the laser-image compositor (native render path, off in wasm); `blur-reference` = the gate-only pupil-sampling reference of the image blur (`blur::reference`, G25.2); `schemars` = JSON Schema of the observation noise and the photometric document (turns on `etendue-scene/schemars`; for etendue-cli's report schemas) |
| `etendue-light` | none | light design (ADR 0015): the predicted share of ring markers found, the search for better lights; native only (rayon) |
| `etendue-cli` | none | lib `etendue_cli` (the pipeline) + binary `etendue` |
| `etendue-wasm` | none | wasm32 build + G0.1 parity in CI job `wasm` |
| `xtask` | none | not published; `emit-schemas`, `check-layering`, `app` (aliases `cargo app`, `cargo app-release`) |
| `etendue-studio` (`web/apps/studio/src-tauri`) | `custom-protocol` (default) | Tauri shell, its own workspace, not published |

CI job `checks` runs clippy and tests with `--all-features` for `etendue-optics`,
`etendue-radiometry`, `etendue-core`, `etendue-scene`, `etendue-kinematics` and `etendue-synth`,
and the Blender script's pure-Python tests.

A crate is added to this table in the same change that creates it.

## Architecture

```
etendue-cli (lib `etendue_cli` + bin `etendue`) ──► etendue-kinematics, etendue-synth ──► etendue-scene ──► vision-calibration-{core,dataset}
etendue-cli, web/apps/studio/src-tauri ──► etendue-light ──► etendue-synth, etendue-core, etendue-scene (light design, ADR 0015)
etendue-synth ──► etendue-kinematics, etendue-core (pose generator and planner, laser stripes, twin)
etendue-cli ──► vision-calibration-{pipeline,detect} (native calibration and every detection: `detect`, `real`; detectors on their own nalgebra)
etendue-synth, etendue-cli ──► calib-targets =0.18.2, ringgrid =0.20.4, chess-corners =2.2.1 (only what calibration-rs does not export; its detectors run on them too)
web/apps/studio/src-tauri (Tauri shell, own workspace) ──► etendue-cli (lib)
etendue-wasm (npm @etendue/wasm) ──► etendue-kinematics ──► etendue-scene, etendue-synth ──► etendue-core ──► etendue-scene, vision-calibration-core
etendue-core ──► etendue-optics ──► nalgebra, libm only (a leaf; calib-light and vision-guidance consume it too)
etendue-core ──► etendue-radiometry ──► nalgebra, libm only (a leaf; calib-light is to consume it, ADR 0013)
web/apps/studio ──► @etendue/wasm, @vitavision/{ui,workbench,three,three-react,charts,stage2d} (npm, from lab-ui)
xtask (emit-schemas, check-layering, check-file-size, app)
```

`cargo xtask check-layering` enforces it (ADR 0001 §2). `etendue-cli`'s lib is the top of the
stack: no workspace crate may depend on it. New crates are created when a phase needs them, never
up front. The module map is `docs/kernel.md`; the design records are `docs/adrs/`.

What each part owns, and the invariants that are easy to break:
- **`etendue-core`**: the optics kernel. `PhysicalCamera` (ADR 0008) is the camera model: an
  `etendue-optics` `CameraOptics` (`optics()`; no `Deref`, so the physical and the calibrated tilt
  stay apart) plus the calibration-rs pinhole (`decompose` into K·H(τ′));
  `from_scene::resolve` turns a scene into projection frames (cameras at their entrance pupils),
  so nothing downstream of the CLI's `load` and the wasm session sees optics. Also lasers,
  triangulation heads, rig coverage, a rig's laser assembly (`assembly`: stripes against the image
  rows, the polygon the planes close), a deterministic Nelder–Mead.
- **`etendue-optics`**: the ecosystem's single home for lens and blur math (ADR 0012):
  `CameraOptics` (thick lens, pupils, focus from the datum S, tilted sensor), the defocus
  footprint (second moments and centroid, exact for an ideal lens, with a `PupilWeighting`), the
  plane of best focus, Airy, the blur budget in calibration-rs's detector vocabulary (Σ in px²
  including I/12), focus references and physical ↔ calibrated tilt. nalgebra and libm only, no
  calibration-rs or etendue types; other workspaces depend on it from crates.io, so keep its API
  small and plain: private modules, everything exported from the root, `#[non_exhaustive]` on
  types that may grow. `etendue-core` re-exports it as `optics::*`.
- **`etendue-radiometry`**: the ecosystem's single home for light transport and readout (ADR
  0013): a pixel's signal and noise, Fresnel and the print under a cover, annuli with soft edges,
  the box radiosity, the mirror criterion (which sees through pixel rays, `RayView`; etendue-core's
  `radiometry::mirror::View` adapts calibration-rs's `CameraModel`). Same leaf rules as
  `etendue-optics`; `etendue-core` re-exports it as `radiometry::*` under the old paths.
- **`etendue-scene`**: versioned JSON documents (scene frame tree, ADR 0002; scenario; baked
  scenario, ADR 0003; robot manifest; projects, library, procedures). A library rig is a
  `RigLayout` (identical units) and optionally its units `as_built` (a calibrated device, from
  `etendue real station`), which it then expands to. No I/O, no kinematics.
  `schemas/` is committed and checked for drift.
- **`etendue-kinematics`**: the only home of FK and IK (URDF via `urdf-rs`, DLS IK with
  deterministic restarts, OPW behind `opw`), and scenario compilation (Ruckig PTP/LIN,
  stop-and-shoot). The robot base is the REP-199 `base` link, the controller frame.
- **`etendue-synth`**: ground truth and datasets, the canonical render camera and remap LUT
  (ADR 0004; the pixel-centre convention is an explicit `PixelCentre`, default `Integer`), board
  geometry as calib-targets prints it (the target faces +Z, print-down is −Y:
  `target = (x/1000 − w/2, h/2 − y/1000)`; `board` is the only place board space meets the target
  frame), render jobs, observation noise, the pose planner, the twin. It also owns the image blur
  (`blur`, feature `images`): a per-pixel PSF field from `etendue-optics` scattered over the
  remapped linear image by `BlurOperator`, at the render's supersampling and over the frame's margin.
- **`etendue-light`**: what a cell's light lets the detector find, without a render, and the search
  for a better light (ADR 0015). The yield model was fitted on renders of coded ring grids: its
  coefficients change only with a new fit and a record, and it refuses other targets. It reads no
  file: `etendue_cli::light` hands it the meshes' pieces and the prints.
- **`etendue-cli`**: the pipeline (`gt`, `render`, `detect`, `calibrate`, `real`, …). One
  detection path: `detect` runs calibration-rs's detector through the dataset runner's
  `detect_target_detail` (`detect/unified.rs`), as `real` does; only what calibration-rs cannot
  describe (a marker board, a PuzzlePole, a ChArUco border other than 1 bit) uses calib-targets
  directly, at its release, with the same corner settings (`detect/front/`: calibration-rs's
  `[detector.chess_corners]`, its Radon locator rebuilt rule for rule and tested against it).
  `calibrate/upstream.rs` is the typed boundary with calibration-rs: configs, seeds and inputs go
  through `strict`, which refuses any key calibration-rs does not read. Blender (ADR 0005) is
  driven by the embedded `blender/etendue_blender/`; its conventions live only in `convert.py`
  (Rx(π) for cameras and emitters, Rx(−π/2) undoing the glTF importer's Y-up). The Blender
  version is pinned in `etendue.toml`; Blender runs locally, never in CI.
- **`etendue-wasm`**: the studio's per-frame kernel. The host reads files; the crate does no I/O.
  Documents cross as JSON text (bit-exact with `float_roundtrip`). The wasm graph has no
  `getrandom`; keep it that way, and never call entropy from kernel code.
- **Studio** (`web/apps/studio`, ADR 0007): React + three.js, with a Tauri 2 shell in `src-tauri`
  (its own cargo workspace; it restates the dev profile and has its own `deny.toml`). The native
  commands run the `etendue_cli` pipeline. `read_text`/`path_exists` and the asset protocol are
  limited to the data root, the datasets folder and what was picked. In a browser (`isTauri()`
  false) the native features are absent.
- **`web/`**: a bun workspace. TypeScript 7, Tailwind v4 with tokens only, oxlint type-aware
  (`web/.oxlintrc.json`, with lab-ui's `tokens-only` rule as a local plugin), oxfmt (width 120).
  `apps/book-demos` builds the book's widgets into `book/src/demos`. `@vitavision/*` comes from
  npm; changes to them are lab-ui PRs. `scripts/check-deps.ts` checks the studio imports only
  what it declares.
- **Robot assets**: `assets/robots/<id>/{robot.urdf, robot.json, LICENSE}` are committed;
  `meshes/*.glb` are git-ignored and rebuilt byte-identically by `tools/robot-assets`.

**calibration-rs dependency: crates.io only**
- `vision-calibration-{core,dataset,pipeline,detect} = "=1.6.1"` (root `Cargo.toml`, an exact
  pin). No `[patch.crates-io]`, no sibling checkout, no clone in CI;
  `cargo xtask check-layering` refuses each of them and checks the wheel pin of `tools/closed-loop`
  (PEP 440 spelling, `1.6.1`).
- Bump calibration-rs in one change: the four requirements, the detector-stack pins
  (`calib-targets`, `ringgrid`, `chess-corners`: the newest versions `vision-calibration-detect`
  accepts), the shell's lock, the wheel, `CALIBRATION_RS` in `etendue-cli`'s
  `calibrate/upstream.rs` (what a real run records; its detection cache is keyed by the release,
  so a run of another one must be calibrated again), `CALIB_TARGETS` in `etendue-cli`'s
  `detect/mod.rs` (what `features.json` records for the detectors etendue takes from calib-targets
  directly; `check-layering` compares it with the lock), a measurement record
  (`docs/measurements/calibration_rs_<v>.md`).
- To try an unreleased calibration-rs, pass a local `[patch.crates-io]` file with
  `cargo --config <file>` (`ETENDUE_CARGO_CONFIG` for `build-npm.mjs` and the e2e setup); never
  commit it (CONTRIBUTING.md).
- Real datasets (`etendue real`, gates R1/T1/P1) resolve only through the git-ignored
  `local/datasets.toml`. The public `kuka_1` and `DS8` come from `vcal sample fetch`; R1's `vcal`
  is `cargo install vision-calibration-cli --version =<pinned>` (or `VCAL=<path>`).
- `serde_json` has `float_roundtrip` enabled workspace-wide, because the default parser
  can be off by one ULP. Keep it: bit-exact round trips of poses and ground truth depend
  on it.

### nalgebra HARD PIN — DO NOT change

```toml
nalgebra = { version = "0.34", features = ["serde-serialize"] }
```

etendue-core exchanges `Isometry3<f64>`, `Point3<f64>`, `Matrix3<f64>` across the
crate boundary into `vision-calibration-core`. A semver-incompatible second nalgebra
in the tree makes those distinct types and breaks every cross-crate call. The pin must
match calibration-rs exactly.

**One exception** (ADR 0001 amendments of 2026-10-19 and 2026-12-13, user decision):
- `vision-calibration-detect` (in `etendue-cli`, for `etendue detect`, `calibrate` and `real`) is
  calibration-rs's detector stack (calib-targets, projective-grid, ringgrid, chess-corners). It
  runs on nalgebra 0.35, as it does in calibration-rs (1.6.1: calib-targets 0.18.2 on
  projective-grid 0.15.1, ringgrid 0.20.4, chess-corners 2.2.1).
- etendue's direct `calib-targets`, `ringgrid` and `chess-corners` are pinned exactly, and the pins
  hold calibration-rs's detectors to the same versions. etendue takes them for what
  calibration-rs's public API does not export (the print model, the marker board and PuzzlePole
  detectors, ring-grid layouts, the G4.2 study): one version of each in both locks.
  Bump them with calibration-rs.
- Its points cross into etendue only as plain arrays (`etendue-cli::detect`).
- `cargo xtask check-layering` allows the second nalgebra for those crates only, refuses a second
  version of any detector-stack crate, and reads the lock without changing it (`--locked`).
- calib-targets and projective-grid accept nalgebra 0.34 or 0.35, ringgrid only 0.35. If a lock
  re-resolution drags part of the stack back to 0.34, it stops compiling and `check-layering`
  fails. Re-resolve with `cargo update -p nalgebra@0.34.2` (the solvers keep 0.34.2, the stack
  takes 0.35 again), in the root and in `web/apps/studio/src-tauri`.

## Conventions

### Small files, split by responsibility

A source file holds one responsibility, and it is split by responsibility long before it is big.
Aim for under 500 lines, tests included. **800 is the limit**, and CI enforces it
(`cargo xtask check-file-size`, `xtask/file-size-allowances.txt`).
- Files that were over the limit when the rule came in have an allowance, which only shrinks.
  A change that touches one of them leaves it smaller, never larger. Lower the allowance with
  `--update` in the same PR.
- Do this as part of the work, unasked. When a change would push a file past the limit, split it
  first, in its own commit: `git mv` the file to `<name>/mod.rs`, then move items verbatim into
  modules named for what they do.
- Never raise an allowance or the limit to make a change fit.

### Delegating to subagents

Choose the cheapest model that is adequate for the task. Fable is for hard, judgment-heavy work
(design, numerics, a review that must not be anchored). Opus, Sonnet or Haiku do the simpler
tasks: surveys, mechanical edits, file splits, doc updates, running the checks, watching CI.

### Coordinate frames

- **World**: +Z up, right-handed.
- **Camera local**: calibration-rs/OpenCV (+Z forward, +X right, +Y down). Camera pose is
  `world_se3_camera: Isometry3<f64>`.
- Laser and target poses are also world-frame isometries. The existing `pose` fields are
  documented as `world_se3_self`; do not rename them.
- Transform naming follows calibration-rs ADR 0009: `a_se3_b` maps b → a. SE3 wire format
  is `{"rotation": [qx,qy,qz,qw], "translation": [tx,ty,tz]}` (nalgebra `Isometry3`
  serde). The frame tree is defined in `docs/adrs/0002-frame-tree.md`.

### Physical optics as source of truth

Physical optics parameters (focal length mm, f-number, focus distance m, principal-plane
gap mm) are the **source of truth**. `fx`/`fy` in the underlying `CameraModel` are
**derived** (`etendue-core::from_scene::derive`, through `PhysicalCamera`), and a scene camera's
`params` must hold the derived pinhole (checked at 1e-9). Never store the derived pixel focal
lengths as authoritative.

### Serde conventions — mirror calibration-rs exactly

```rust
#[serde(tag = "type", rename_all = "snake_case")]  // on enums
#[serde(flatten)]                                   // on embedded param structs
#[serde(alias = "tau_x")]                           // on renamed fields
```

## Constraints

1. **calibration-rs is a dependency, never a fork or vendor.** Any new functionality
   added to `vision-calibration-core` (e.g. an aperture model, ADR 0008) is a
   separate upstream PR with explicit user review before merge.

2. **Commit only when explicitly asked.** Never commit speculatively.

3. **No speculative scaffolding.** Each milestone creates only what it needs. Do not
   pre-create modules, types, or files for future milestones.

4. **Cargo.lock is committed** (etendue ships binaries). Do not add it to
   `.gitignore`.

5. **`--all-features` per crate only**, following the feature matrix above. Never pass
   it workspace-wide.

6. **Single homes for math.** No FK/IK outside `etendue-kinematics`. No camera-model
   math outside calibration-rs. No rendering code in `etendue-core`.

7. **Every gate result is written to `docs/measurements/` with the commit SHA.** If a
   gate is mis-set, report the measured value and ask. Never relax a gate silently.

8. **Upstream changes are drafts until the user reviews them.** That covers
    calibration-rs, calib-targets-rs, and lab-ui. Prepare them in a separate worktree or
    branch, and never merge or push them unasked.

## Defocus physics gotchas

These are hard-won lessons from M4; do not break them:

**Gotcha 1**: `ScheimpflugParams::compile()` is a *geometric sensor-plane remap* (it
produces a homography that remaps pixels onto the tilted sensor). It is NOT the defocus
/ focus model. Do not call it to compute CoC or the plane of best focus — those are
`PhysicalCamera`'s.

**Gotcha 2**: `CameraParams::build()` compiles the Scheimpflug tilt into a homography
and the resulting `CameraModel` **loses the tilt angles** — they are baked into the
homography matrix and are not recoverable from the built model. Therefore keep
`CameraParams` (as the scene documents and `PhysicalCamera` do) as the source of truth for tilt.
Never reconstruct `ScheimpflugParams` from a built `CameraModel`.

**Gotcha 3**: calibration-rs's (OpenCV's) tilted plane is the virtual image plane in front of the
projection centre; the real sensor is its reflection through the lens. `PhysicalCamera` (ADR 0008)
defines its sensor so its projection equals calibration-rs's to 1e-12 px and uses calibration-rs's
tilt angles throughout. (The removed thick-lens CoC formulas, `docs/derivations/scheimpflug_pobf.md`,
measured tilt with the opposite sign of `tilt_x`: mind it when reading that derivation.)

**Gotcha 4**: a pinhole's centre of projection is the **entrance pupil**, not a principal or
nodal point; the camera's pose is its **mechanical frame** (the image-plane datum). Only
`PhysicalCamera` converts between them; never offset a pose by an optical distance elsewhere.

**Gotcha 5**: kernel math that crosses into wasm must be bit-identical (G0.1). `+ − × ÷` and `sqrt`
are exactly rounded everywhere, but `sin`, `cos`, `atan2`, `asin`, `acos` and `hypot` are not:
native builds call the system libm, wasm Rust's port. Use the `libm` crate for every transcendental
in kernel code (`optics::camera`, `optics::paraxial`, `head`, `etendue-kinematics::rot`), and build
rotations from `libm` sines rather than nalgebra's `from_axis_angle`/`from_euler_angles`. Dynamic
matrix products (`DMatrix * DMatrix`) go to `matrixmultiply`, whose native kernels fuse multiply-adds
and whose wasm path does not: sum small products in order (`etendue-kinematics::fk::jjt`).

## Quality gates — verify before every report

Run the checks block of `CONTRIBUTING.md#checks` (Rust, wasm32, the shell, and web when `web/` or
`etendue-wasm` changes, studio e2e included). All must be clean. When `etendue-wasm` or anything on
the projection path changes, also run gate G0.1 (`docs/measurements/README.md`). CI runs on
ubuntu, macOS and Windows; a clean local run is necessary, not sufficient.

## Pointers

| Resource | Location |
|---|---|
| Roadmap (what works, the steps now, paused, deferred) | `docs/pivot/PLAN.md` |
| Finished phases P0–P30 and the original handoff | `docs/history/` |
| ADRs | `docs/adrs/` |
| Gate measurements, index and commands | `docs/measurements/README.md` |
| Kernel module map | `docs/kernel.md` |
| User docs (mdBook) | `book/`; `README.md` is user-facing and links no dev material |
| Developer guide (layout, build, checks, conventions, releases) | `CONTRIBUTING.md` |
| Project format, component library | `examples/etendue-project.json`, `examples/library/`; `etendue project check` (ADR 0009) |
| calibration-rs | crates.io `vision-calibration-*`, https://github.com/VitalyVorobyev/calibration-rs |

## Roadmap

See `docs/pivot/PLAN.md`: the aim now is a short path from an idea to an image and a detection, and a
step is stated as what a user can do after it. Everything etendue has calibrated is synthetic, except the real-data
track (P20). Private datasets give aggregate numbers only in anything committed; their paths live
in the git-ignored `local/`.
