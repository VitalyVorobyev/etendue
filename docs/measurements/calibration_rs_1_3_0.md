# calibration-rs 1.3.0: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.2.0 | **=1.3.0** | crates.io |
| `vision-geometry` (transitive, through calibration-rs) | 1.2.0 | 1.3.0 | crates.io |
| `vision-calibration` wheel | 1.2.0 | 1.3.0 | PyPI, used by `tools/closed-loop` |
| detector stack (calib-targets 0.18.0, projective-grid 0.15.0, ringgrid 0.19.3, chess-corners 2.1.1) | unchanged | unchanged | etendue's exact pins stay |

1.3.0 adds detector options and changes no default:
- `[detector.chess_corners] refiner`, with two forms:
  - `saddle_point`, with `radius`, `max_offset`, `det_margin` and `min_abs_det`;
  - `radon_locator`, with `max_distance_px`, `threshold_value` and `on_unmatched`.
- The PuzzleBoard takes the chess-corner options.
- A PuzzleBoard target gains `origin_row` and `origin_col`.

`etendue detect` uses them (`one_detection_path.md`). The shell's lock moves the same 7 packages as
the root lock, and nothing else. The wasm graph still has no `getrandom`.

## When and where

- Measured 2026-12-13 on an Apple M4 Pro, macOS 27.2, with rustc 1.95.0, bun 1.4.2 and node 24.20.
  Another job's builds and Blender renders were running (load 60–70).
- etendue branch `p26b/one-detection-path`, commit `fa21e84` (the bump), on `main` at `42a42bd`.
- Compared with `main` at `42a42bd` (calibration-rs 1.2.0), built from a worktree of it.
- R1's `vcal` comes from `cargo install vision-calibration-cli --version =1.3.0 --locked`, into a
  scratch root.
- `kuka_1` and `DS8` come from `vcal sample fetch`.

## What changed for etendue

- **Runs kept with 1.2.0.** The detection cache is keyed by the release, so `real replay` and
  `real twin` refuse such a run with `OtherCalibrationRs`. Calibrate it again.
- **Schemas.** The scene, library, photometric-cell and replay-report schemas, and their TS types,
  gain the PuzzleBoard target's `origin_row` and `origin_col`. These are calibration-rs's
  `TargetSpec`, embedded.

## Reports, 1.2.0 against 1.3.0

`etendue calibrate` on the examples' ground truth, exact and then with 0.5 px noise (seed 3,
2 trials). Both builds produce the same ground truth, byte for byte.

| Example | Exact | Noisy | Verdict |
|---|---|---|---|
| closed_loop_ur5e | byte-identical | byte-identical | PASS, same |
| eye_in_hand_ur5e | byte-identical | byte-identical | PASS, same |
| eye_to_hand_ur5e | byte-identical | byte-identical | PASS, same |
| laser_ur5e | byte-identical | byte-identical | PASS, same |
| laser_scheimpflug_ur5e | byte-identical | byte-identical | PASS, same |
| rig3_laser_ur5e | byte-identical | byte-identical | PASS, same |
| ringgrid_cover_ur5e (not calibrated in CI) | byte-identical | not run | the same report |

## Gates

| Gate | 1.2.0 (record) | 1.3.0 | Result |
|---|---|---|---|
| R1 `kuka_1` | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 571 differ, verdict pass | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 571 differ, verdict pass | PASS |
| R1 `DS8` | 33 / 42, mean 0.2581 px, rms 0.2225 px, 0 of 219 494 differ, verdict warn | 33 / 42, mean 0.2581 px, rms 0.2225 px, 0 of 219 494 differ, verdict warn | PASS |
| T1 exact | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS |
| T1 scatter, gated std / σ | `kuka_1` 0.93–1.10, `DS8` 0.93–1.04 (200 trials) | `kuka_1` 0.93–1.10, `DS8` 0.93–1.04 (200 trials); T2 variance factors 2.76 and 36.94 as before | PASS (bar 0.85–1.15) |
| G0.1 wasm parity | 0 mismatches (219 176 values) | 0 mismatches (219 176 values) | PASS |
| G2.1 wasm size (gzip) | 929 105 B | 930 611 B (limit 1 572 864; +1 506 B, `vision-calibration-core` 1.3.0 in the kernel) | PASS |
| G13.1 native rows = the wheel's (1.3.0) | max \|Δ\| 2.2e-13, 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug) | 2.2e-13, 5.6e-13, 1.1e-12 | PASS |
| G5.1, G5.3, G5.3b closed loops | PASS | PASS (the examples' reports above) | PASS |

The real-data numbers are aggregates of the public datasets. Every number is as on 1.2.0, except
the wasm size.

## Procedure

```bash
cargo install vision-calibration-cli --version =1.3.0 --locked --root <scratch>           # vcal
VCAL=<scratch>/bin/vcal cargo test --release -p etendue-cli --test r1 -- --ignored --nocapture   # R1
cargo test --release -p etendue-cli --test t1 -- --ignored --nocapture                     # T1, T2
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # the examples, each build
etendue calibrate ds/<e> -o <v>/<e>.exact.json
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
```
