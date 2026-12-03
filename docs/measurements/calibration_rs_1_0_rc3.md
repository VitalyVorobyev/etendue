# calibration-rs 1.0.0-rc.3: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.0.0-rc.1 | **=1.0.0-rc.3** | crates.io |
| `vision-calibration` wheel | 1.0.0rc1 | 1.0.0rc3 | PyPI, used by `tools/closed-loop` |
| calib-targets (calibration-rs's detectors) | 0.16.3 | 0.17.0 | etendue's own requirements stay at 0.16, so both are in the tree |
| projective-grid | 0.14.4 | 0.14.6 | detector stack, nalgebra 0.35 |

nalgebra stays at 0.34.2 (0.35 for the detector stack only), and the wasm graph still has no
`getrandom`.

## When and where

- Measured 2026-12-03, Apple Silicon, macOS, rustc 1.95.0.
- etendue branch `deps/vision-calibration-1.0.0-rc.3`, commit `a66a647`. It is compared with
  `main` at `c412a90` (calibration-rs 1.0.0-rc.1), built in a separate clone.

## What changed for etendue

- **Compile.** `dataset_runner::DatasetRun` replaces `calibrate_dataset` (`real/run.rs`).
- **Seeds.** `RigHandeyeConfig.manual_init` is gone (rc.3). A rig hand-eye stage with intrinsics
  seeds runs the seeded steps. A joint laser stage with intrinsics seeds runs its warm-start rig
  hand-eye in etendue, seeded, and gives its export to the joint solve as `rig_handeye`. That is
  what calibration-rs's own seeded warm start does, but that one is crate-private.
  `tools/closed-loop` does the same through the wheel.
- **Configs.** The joint laser stage's `fix_target` goes to `joint_optimize.fix_target_pose`
  (was `fix_target_ref`).
- **Datasets.** A synthetic `laserline_device` dataset no longer lists `robot_poses`,
  `pose_convention` or `pose_pairing` in `dataset.json`, because rc.2's validator refuses them on
  a topology without a robot. `robot_poses.json` still carries the poses.
- **Schemas.** A ring-grid target loses `center_method`, which is now a detection setting under
  calibration-rs's `[detector]`. Every target kind refuses unknown keys. The report schemas gain
  the `parameter_conditioning` quality check, and the studio labels it.
- **Upstream behaviour (not etendue's).** A Levenberg–Marquardt solve stops within 0.01σ of its
  minimum. The rig hand-eye refines the camera extrinsics by default
  (`handeye_optimize.refine_cam_se3_rig = true`; a procedure's `refine_rig` still sets it). The
  joint laser stage refines every camera parameter its warm start estimated.

## Reports, 1.0.0-rc.1 against 1.0.0-rc.3

`etendue calibrate` on the six examples' ground truth (exact, then 0.5 px noise, seed 3, 2 trials).

| Example | Exact: rows identical | Exact: largest move | Verdicts |
|---|---|---|---|
| closed_loop_ur5e | 2 of 25 | cam_right cx 7.1e-4 → 4.8e-6 px | PASS, same |
| eye_in_hand_ur5e | 25 of 25 | — | PASS, same |
| eye_to_hand_ur5e | 2 of 25 | cam_left cx 6.4e-4 → 4.1e-6 px | PASS, same |
| laser_ur5e | 2 of 33 | cam_right cx 7.1e-4 → 4.8e-6 px | PASS, same |
| laser_scheimpflug_ur5e | 6 of 37 | hand-eye translation 1.1e-5 → 2.8e-7 mm | PASS, same |
| rig3_laser_ur5e | 3 of 48 | rig_cam0 cy 5.0e-4 → 7.4e-6 px | PASS, same |

On exact input, every row that moves comes closer to the truth: the solves stop nearer their
minimum. The worst gated row was at 1.4 % of its limit and is now under 0.1 %. The noisy runs move
by up to a few pixels in the principal points, as the noise realisation's minimum shifts. Their
verdicts are unchanged.

## Gates

| Gate | 1.0.0-rc.3 | Result |
|---|---|---|
| G0.1 wasm parity | 0 mismatches (219 176 values) | PASS |
| G2.1 wasm size (gzip) | 907 382 B (limit 1 572 864) | PASS |
| G5.1 closed loops (closed_loop, `--camera cam_left`, eye-in-hand, eye-to-hand) | PASS | PASS |
| G5.3 / G5.3b laser closed loops | PASS | PASS |
| G13.1 native rows = the wheel's | max \|Δ\| 2.2e-13 (closed_loop), 1.6e-13 (`--camera`), 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug, the seeded route, local) | PASS |

Other checks:
- `cargo test --workspace --locked` passes, and so do the shell's tests.
- clippy is clean with `-D warnings`, including `--all-features` per crate, wasm32 and the shell.
  `cargo doc` with `-D warnings` is clean.
- `cargo xtask check-layering` (both manifests), `check-file-size` and `emit-schemas --check` pass.
- The CLI smoke test and `project check examples` pass.
- Web: generate:types:check, check:deps, typecheck, lint, format, unit tests (studio 116,
  book-demos 10, scripts 22) and build pass.
- Studio e2e: 50 pass, 1 skipped.
- `tools/closed-loop` unit tests pass on the rc3 wheel.

**Not re-run.** These stay as measured on rc.1 ([calibration_rs_1_0.md](calibration_rs_1_0.md)):
- G16.2;
- G17.1, which the new `refine_cam_se3_rig` default is expected to move: with the defaults the
  predicted σ was short by up to 2.4×;
- G18.1 and G18.2;
- R1 and T1 (local datasets, and `vcal` 1.0.0-rc.3);
- the P20d laser rigs.

## Procedure

```bash
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # six examples
etendue calibrate ds/<e> -o <v>/<e>.exact.json                                             # v = rc.1 build (main), rc.3 build
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
```
