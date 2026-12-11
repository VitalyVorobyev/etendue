# calibration-rs 1.1.0: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.0.0-rc.3 | **=1.1.0** | crates.io |
| `vision-calibration` wheel | 1.0.0rc3 | 1.1.0 | PyPI, used by `tools/closed-loop` |
| ringgrid (calibration-rs's detectors) | 0.16.0 | 0.19.2 | detector stack, nalgebra 0.35 |
| radsym (ringgrid's) | 0.4.3 | 0.4.4 | its box-image-pyramid 0.4.2 leaves the tree |

calibration-rs 1.1.0 is tag `v1.1.0`, commit `7c92dfc444ec1ad6b469ff27c176f764b42dc65e`. The bump
also takes in 1.0.0-rc.4 and 1.0.0. Neither breaks the API from rc.3, and 1.1.0 is additive. It adds
robust rig init (`rig.pose_averaging`) and holds k1 and k2 in the linear stage
(`intrinsics_init.hold_fixed_k1_k2`). Both are opt-in and off by default.

These do not move: projective-grid (one copy, 0.14.6), calib-targets (calibration-rs's detectors
on 0.17.0, etendue's own requirements on 0.16, so both are still in the tree), and nalgebra (0.34.2,
with 0.35 for the detector stack only). The wasm graph still has no `getrandom`. The shell's lock
moves the same nine packages as the root lock, and nothing else.

## When and where

- Measured 2026-12-11, Apple Silicon, macOS, rustc 1.95.0, wasm-pack 0.15.1.
- etendue branch `deps/calibration-rs-1.1.0` (the uncommitted bump on top of `main` at `b5513fa`).
  It is compared with `main` at `b5513fa` (calibration-rs 1.0.0-rc.3), built in a separate
  worktree.

## What changed for etendue

Nothing in etendue's code. The bump changes the four requirements, both locks and the wheel.
The JSON schemas and TS types are unchanged (`emit-schemas --check`).

## Reports, 1.0.0-rc.3 against 1.1.0

`etendue calibrate` on the six examples' ground truth (exact, then 0.5 px noise, seed 3,
2 trials). The ground truth is the same from both builds, byte for byte.

| Example | Exact: rows identical | Noisy: rows identical | Verdicts |
|---|---|---|---|
| closed_loop_ur5e | 25 of 25 | 50 of 50 | PASS, same |
| eye_in_hand_ur5e | 25 of 25 | 50 of 50 | PASS, same |
| eye_to_hand_ur5e | 25 of 25 | 50 of 50 | PASS, same |
| laser_ur5e | 33 of 33 | 66 of 66 | PASS, same |
| laser_scheimpflug_ur5e | 37 of 37 | 74 of 74 | PASS, same |
| rig3_laser_ur5e | 48 of 48 | 96 of 96 | PASS, same |

All twelve report files are byte-identical between the two builds. The worst gated row stays at
0.18 % of its limit (eye_in_hand_ur5e). This is expected: 1.1.0's new behaviour is opt-in, and
rc.4's ringgrid 0.19 changes only ring-grid detection, which the analytic examples do not run.

## Gates

| Gate | 1.1.0 | Result |
|---|---|---|
| G0.1 wasm parity | 0 mismatches (219 176 values) | PASS |
| G2.1 wasm size (gzip) | 913 346 B (limit 1 572 864); `main` built here gives 910 469 B, so the bump adds 2 877 B | PASS |
| G5.1 closed loops (closed_loop, `--camera cam_left`, eye-in-hand, eye-to-hand) | PASS | PASS |
| G5.3 / G5.3b laser closed loops | PASS | PASS |
| G13.1 native rows = the wheel's (1.1.0) | max \|Δ\| 2.2e-13 (closed_loop), 1.6e-13 (`--camera`), 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug, the seeded route, local) | PASS |

Other checks:
- `cargo test --workspace --locked`: 329 passed, 0 failed, 8 ignored.
- clippy is clean with `-D warnings`, for the workspace and for wasm32. `cargo fmt --check` is clean.
- `cargo xtask check-layering`, `check-file-size` and `emit-schemas --check` pass.
- The CLI smoke test (`validate` and `bake` of the six examples) and `project check examples` pass.
- `tools/closed-loop` unit tests pass on the 1.1.0 wheel.

**Not re-run.** These stay as measured on rc.3 ([calibration_rs_1_0_rc3.md](calibration_rs_1_0_rc3.md))
or on rc.1 ([calibration_rs_1_0.md](calibration_rs_1_0.md)):
- G16.2, G17.1, G18.1, G18.2 and the P20d laser rigs. They are slow and need no private data, but
  this bump moves no report row on the examples, and 1.1.0's changes are opt-in, so they were left
  to the next bump that moves results;
- R1 and T1. They need the git-ignored `local/datasets.toml` and `vcal` 1.1.0, which this
  machine's run did not set up. rc.4's ringgrid 0.19 changes ring-grid detection, so a real
  ring-grid dataset may move;
- the per-crate `--all-features` clippy and tests, the Blender script tests, `cargo doc`, the web
  checks and the studio e2e. CI runs them on the PR.

## Procedure

```bash
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # six examples
etendue calibrate ds/<e> -o <v>/<e>.exact.json                                             # v = rc.3 build (main), 1.1.0 build
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
cmp rc3/<e>.exact.json v110/<e>.exact.json                                                 # likewise .noise.json
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
```
