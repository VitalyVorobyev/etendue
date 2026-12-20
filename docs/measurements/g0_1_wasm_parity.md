# G0.1 — WASM build and wasm/native projection parity

- Gate: **G0.1** (`docs/pivot/PLAN.md`, P0-3)
- Criterion: `vision-calibration-core` and a stub `etendue-wasm` build for
  `wasm32-unknown-unknown` and are callable from Node; projecting points through
  the `Scene::default_mvp()` camera gives the native result **bit-for-bit**.
- Result: **PASS**. 1462 output values, 0 differing bits.
- Measured: 2026-09-26, on etendue commit `56a374f` (clean tree). The result is
  identical to the pre-commit run on the `7511993-dirty` working tree.
- Re-run 2026-10-17 on calibration-rs 0.9.0 (etendue `e989eed`): **PASS**, 2920 output values (the
  probe set has grown since the first run), 0 bit mismatches (`calibration_rs_0_9.md`).

## Environment

| Item | Version |
|---|---|
| Host | macOS, Apple silicon (aarch64-apple-darwin) |
| Rust toolchain | 1.95.0 (`rust-toolchain.toml`) |
| calibration-rs | `v0.8.1-1-g9896a990` (sibling checkout via `[patch.crates-io]`, code identical to the v0.8.1 release) |
| wasm-pack | 0.15.0 (`--target nodejs --release`, wasm-opt on) |
| Node | v24.20.0 |

## Procedure

```bash
wasm-pack build crates/etendue-wasm --target nodejs --release
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json
```

- `g01_parity.mjs` builds the probe points in JS: a 9×9×9 lattice filling a
  0.2 m cube around the default target centre `(0, 0, 0.30)`, plus the camera
  centre and a point behind the camera. That is 731 points.
- It fetches the scene with `default_mvp_scene_json()`, runs
  `project_points(scene_json, 0, xyz)` in the wasm module, and writes the inputs
  and outputs as IEEE-754 bit patterns.
- `g01_verify` decodes the exact input bits and runs the same
  `project_points_world` natively on `Scene::default_mvp()`. It then compares
  every output bit.
- The wasm side therefore also covers the scene's JSON round trip, which
  `json_round_trip_is_bit_exact` checks on the native side.

## Result

```text
G0.1 wasm/native projection parity
  points:            731
  imaged:            729
  not imaged (NaN):  2
  output values:     1462
  bit mismatches:    0
  max |Δ| (px):      0e0
  result:            PASS (bit-for-bit)
```

**Negative control:** flipping the last bit of one wasm output value in the
probe file makes the verifier report `bit mismatches: 1` and exit 1.

**Scope of the claim:** the default camera has zero Scheimpflug tilt and no
distortion. The tilt compilation evaluates `sin`/`cos` only at 0, which every
libm returns exactly. Everything else on the projection path uses IEEE-754
correctly-rounded operations (`+ − × ÷ √`), so bit-exactness is expected. Transcendental functions (`sin`,
`cos`, `atan2` in tilted-sensor compilation and in distortion models) go through
the platform libm natively and Rust's `libm` port on wasm32. Those can differ by
an ULP. Any later parity gate that involves tilt or distortion must state its
tolerance explicitly and not assume bit equality.

## Build findings

1. **Upstream `vision-calibration-core` does not build for wasm32 as released
   (v0.8.1).**

   ```text
   $ cargo build -p vision-calibration-core --target wasm32-unknown-unknown   # in calibration-rs
      Compiling getrandom v0.4.3
   error: The wasm32/64-unknown-unknown are not supported by default; you may need
          to enable the "wasm_js" crate feature.
   ```

   The cause is `rand = "0.10"` with default features (`sys_rng`/`thread_rng`),
   which pulls in `getrandom` 0.4. Core only needs seeded `StdRng` (`ransac.rs`).
   `vision-calibration-dataset` builds for wasm32 unchanged.

2. **Upstream fix, drafted and not merged.** The branch `feat/core-wasm32` lives
   in the worktree `../calibration-rs-wasm` and is uncommitted, pending user
   review. It makes these changes:
   - The workspace `rand` gets `default-features = false`.
   - Core adds `features = ["std", "std_rng"]`.
   - `vision-calibration-bench` keeps the old defaults through `thread_rng`.
   - A `wasm32` CI job is added.

   After the change, `getrandom` is gone from core's wasm32 graph. core and
   dataset build for wasm32. calibration-rs's own gates pass:
   - `cargo fmt --check`
   - `clippy --workspace --all-targets --all-features -D warnings`
   - `cargo test --workspace --all-features` (797 passed, 0 failed)
   - `xtask emit-schemas --check`

   `Cargo.lock` is unchanged. `rand` is not in core's public API, so the change
   is semver-neutral.

3. **etendue-side workaround, used for this measurement.** `etendue-wasm`
   declares `getrandom` 0.4 and 0.3 with `wasm_js` as wasm32-only dependencies.
   Through feature unification this selects the JS backend for the whole graph.
   The two versions come from different sources:
   - 0.4 comes via core's `rand` 0.10. It can be dropped once the upstream
     draft ships.
   - 0.3 comes via `etendue-core` → `argmin-math` (`vec` feature) → `rand` 0.9.

   The kernel never draws OS entropy; these shims exist only so the graph
   compiles.

## Size (informational, not a G0.1 criterion)

`etendue_wasm_bg.wasm`, release build, wasm-opt: **227,746 B raw /
87,663 B gzip -9**. G2.1 (≤ 1.5 MB gzipped) applies to the P2-1 API surface,
not this stub.

## Re-run on the P2-1 API (2026-09-27)

P2-1 replaced the stub surface: `default_mvp_scene_json` and the `etendue-core` `Scene`
path are gone. The probe now runs the published npm package (`build-npm.mjs`, `--target
web`, loaded in Node with `initSync`) on `examples/eye_in_hand_ur5e` with its UR5e model,
through `EtendueScene.projectPoints` for **both** cameras, at a fixed camera pose tilted 20°
about world X.

```text
G0.1 wasm/native projection parity
  points per camera: 730
  cam_left           imaged 729, not imaged (NaN) 1
  cam_right          imaged 729, not imaged (NaN) 1
  output values:     2920
  bit mismatches:    0
  max |Δ| (px):      0e0
  result:            PASS (bit-for-bit)
```

- Measured on etendue commit `71e7b8a` (branch `pivot/p2`), calibration-rs `b7e470b2`
  (v0.8.1 + calibration-rs#119).
- Both cameras carry Brown–Conrady distortion (`k1`, `k2` ≠ 0). Forward projection
  evaluates the distortion polynomial only (`+ − × ÷`), so bit equality still holds; the
  scope note above applies to tilt and to anything calling `sin`/`cos`/`atan2`.
- The camera pose crosses the boundary as 7 `f64`s (`Float64Array`), exact by
  construction; the scene crosses as JSON text parsed with `float_roundtrip`.
- The `getrandom` 0.3 shim is gone: `etendue-wasm` no longer depends on `etendue-core`
  (and so not on `argmin-math` → `rand` 0.9). The 0.4 shim stays until etendue requires a
  calibration-rs release that includes calibration-rs#119 (merged 2026-09-27, `b7e470b2`).

## Re-run on calibration-rs 0.8.2 (2026-09-27)

The same probe, after calibration-rs 0.8.2 replaced the fixed-point undistortion with Newton's
method (#122). Forward projection is unchanged upstream, and the wasm graph no longer needs a
`getrandom` backend.

```text
G0.1 wasm/native projection parity
  points per camera: 730
  cam_left           imaged 729, not imaged (NaN) 1
  cam_right          imaged 729, not imaged (NaN) 1
  output values:     2920
  bit mismatches:    0
  max |Δ| (px):      0e0
  result:            PASS (bit-for-bit)
```

- Measured on etendue commit `ecc9741` (branch `pivot/p4-corners`), calibration-rs `v0.8.2`
  (`ce883adf`).
- Re-run 2026-10-19 on branch `p9b/scene-optics` with the probe extended by a physical camera
  (ADR 0008): `cam_left` with a thick lens, its pupil off H and a tilted sensor, loaded through
  the session's projection-frame resolution; plus `deriveOptics` (compared as JSON text) and
  `mechSe3Projection`. 4380 output values, **0 bit mismatches**.
- Re-run 2026-10-19 on branch `p10a/head-kernel`, the probe extended by a triangulation head:
  - `headMap` on 16 × 12 (1344 values), `headSection`, `headScheimpflug`, and a square-sensor
    `headOptimise` (about 100 Nelder–Mead iterations), compared as bits and JSON text;
  - result: 5724 output values, **0 bit mismatches**.

  The head first failed by one ulp in the Scheimpflug tilt and in 129 map values.
  `atan2`, `asin`, `acos` and `hypot` are the system libm's natively and Rust's port in wasm.
  The kernel now uses the `libm` crate for every transcendental (CLAUDE.md gotcha 6).
- Re-run 2026-10-19 on branch `p11/rigs`, the probe extended by a ring of three heads' coverage
  (`rigCoverage` on 20 × 20 × 16, 12,800 counts). Result: 18,524 values, **0 mismatches**.
- Re-run 2026-10-19 on branch `p12/robot-jog`, the probe extended for gate G12.1:
  - the UR5e's link poses at 1000 seeded joint vectors (91,000 values);
  - a TCP with its manipulability;
  - an IK answer from a nearby seed (JSON text).

  Result: 109,524 values, **0 mismatches**. The first run had 10,983 mismatches, from two causes:
  - **Transcendentals.** Joint rotations and URDF `rpy` went through nalgebra's `sin`/`cos`, which
    are the system libm's natively. `etendue-kinematics::rot` now builds them with `libm`, and IK's
    rotation error uses `libm::atan2`.
  - **Matrix products.** IK's and the manipulability's `J·Jᵀ` and `Jᵀ·y` were `DMatrix` products.
    nalgebra hands those to `matrixmultiply`, whose native kernels fuse multiply-adds and whose
    wasm path does not. They are now summed in order (`fk::jjt`).
- Re-run 2026-10-19 on branch `p13c/compare` (on `c812423`). The probe now also covers
  `observe`: noisy observations of rig3_laser_ur5e's ground truth with every noise term on
  (70 captures, 106,524 pixel values), compared as JSON text. Result: 216,048 values,
  **0 mismatches**.
- Re-run 2026-10-19 on `64639cb` (branch `p10c/stripe`). The head map carries three more fields
  (the imaged beam thickness and the pixel, 576 values), and the probe's laser is focused at its
  aim (`waist_distance_m`). Result: 216,624 values, **0 mismatches**.
- Re-run 2026-10-19 on branch `p11b/slices`: the ring's sharp ranges along each camera's axis
  (`rigSharpness`, JSON text) are added. Result: 216,630 values, **0 mismatches**.
- Re-run 2026-12-11 on `b96c03d` (branch `p24b/scene-photometry`), after the scene gained the
  annular light and the target surface (types only; the probe is unchanged). Result: 219,176
  values, **0 mismatches**.
- Re-run 2026-12-19 on `55b5747` (branch `p29/blur-export`, calibration-rs 1.5.0), the probe
  extended by the blur preview (P29 step 3a): `blurField` on 40 × 32 nodes of `cam_left` (its
  Brown–Conrady model) over the board's plane turned 0.3 rad, with thick-lens optics of a sensor
  tilted `[0.02, −0.01]` rad (Lambertian pupil fill on every node, 7 685 values), `blurKernel`
  at three pixels (JSON text, with the 64-point outline) and `blurFocusLine` (33 pixels). Result:
  313 663 values, **0 mismatches** (a flipped bit in the field is reported). The gzipped module is
  1 010 014 B (G2.1, limit 1 572 864).
- Re-run 2026-12-20 on `376279f` (branch `p30/light-field`), the probe extended by a cell's
  light field (P30 step 1) on `white_cell_ur5e` at its first capture: `solveCell` (8 patches
  along each axis, 384 patches), `lightField` (one view, JSON text), `cellPatches`, `mirrorGlare`
  with the frames (the walls in its contrast) and `cellIrradiance` at two points (4 values,
  compared bit for bit). Result: 314 051 values, **0 mismatches**. The gzipped module is
  1 039 691 B (G2.1, limit 1 572 864).
- Re-run 2026-12-20 on `4a3e2e9` (branch `eco/radiometry-crate`, ADR 0013, merged with main at
  `2da384e`), after the light transport moved from `etendue-core::radiometry` to the leaf crate
  `etendue-radiometry` (the mirror criterion now sees through a closure of pixel rays). The probe
  is unchanged. Result: 314 051 values, **0 mismatches**. The probe file (inputs and wasm outputs
  as bit patterns) is byte-identical to the one main writes (`cbce7bc`; first measured on
  `895be28`, before the merge), so the move changed no output. The gzipped module is
  1 039 291 B (G2.1, limit 1 572 864).
- Re-run 2026-12-20 on `870890a` (branch `eco/radiometry-additions`), after the exact
  irradiance of a ring and a rectangle on a tilted element (ADR 0013, C1 and B3) and the leaf's
  additions for calib-light. The probe is unchanged; its light-field block (`white_cell_ur5e`)
  has no direct light on a tilted target, so the change of tier 3 does not reach it. Result:
  314 051 values, **0 mismatches**. The probe file is byte-identical to the one main writes
  (`5545b6e`). The gzipped module is 1 039 925 B (G2.1, limit 1 572 864).
