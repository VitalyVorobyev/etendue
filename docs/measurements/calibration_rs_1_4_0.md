# calibration-rs 1.4.0: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.3.0 | **=1.4.0** | crates.io |
| `vision-geometry` (transitive, through calibration-rs) | 1.3.0 | 1.4.0 | crates.io |
| `vision-calibration` wheel | 1.3.0 | 1.4.0 | PyPI, used by `tools/closed-loop` |
| detector stack (calib-targets 0.18.0, projective-grid 0.15.0, ringgrid 0.19.3, chess-corners 2.1.1) | unchanged | unchanged | etendue's exact pins stay: `vision-calibration-detect` 1.4.0 asks for the same versions |

1.4.0 changes one default: the saddle point is now the corner localizer of a chessboard and a
PuzzleBoard (`[detector.chess_corners]`'s `refiner`, calibration-rs #527). Its release notes list
nothing else that reaches etendue.

- `etendue detect` states its corner setting for every kind, and its defaults were already the
  saddle point for these two kinds (`one_detection_path.md`), so its detections do not move.
- `etendue real calibrate` runs a manifest with calibration-rs's defaults, so **a real chessboard
  or PuzzleBoard run detects differently** unless its manifest states the refiner. R1 below shows
  the size of it on the two public datasets.

Both locks move the same 7 packages, and nothing else. The wasm graph still has no `getrandom`.

## When and where

- Measured 2026-12-16 on an Apple M4 Pro, macOS 27.2.1, with rustc 1.95.0, bun 1.4.2 and
  node 24.20. Other programs were running (load about 25).
- etendue branch `deps/calibration-rs-1.4.0`, commit `1b882c8` (the bump; the `--corners chess`
  change came after it and touches no number here), on `main` at `833f234`.
- Compared with `main` at `833f234` (calibration-rs 1.3.0), built in the same checkout.
- R1's `vcal` comes from `cargo install vision-calibration-cli --version =1.4.0 --locked`, into a
  scratch root.
- `kuka_1` and `DS8` are calibration-rs's public samples (`vcal sample fetch`).

## What changed for etendue

- **Runs kept with 1.3.0.** The detection cache is keyed by the release, so `real replay` and
  `real twin` refuse such a run with `OtherCalibrationRs`. Calibrate it again. A chessboard or
  PuzzleBoard run then gives other numbers (the new default), as R1's do.
- **`--corners chess`.** It asked calibration-rs for the ChESS strategy and nothing else, which on
  1.4.0 would have meant the saddle point for a chessboard and a PuzzleBoard. It now states
  1.4.0's new `refiner = { center_of_mass = {} }`, so it is ChESS's centre of mass for every kind,
  as before (`detect::front::tests::chess_is_the_centre_of_mass_on_a_chessboard`).
- **Schemas.** None moves (`cargo xtask emit-schemas --check` and etendue-cli's `schemas` test).

## Reports, 1.3.0 against 1.4.0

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
| ringgrid_cover_ur5e (not calibrated in CI) | byte-identical | not run | the same report; on both releases its closed-loop check fails, since `etendue calibrate` gives the cover to no workflow (mean reprojection 0.0011 px) |

## Gates

| Gate | 1.3.0 (record) | 1.4.0 | Result |
|---|---|---|---|
| R1 `kuka_1` | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 571 differ, verdict pass | 30 / 30, mean 0.1237 px, rms 0.0976 px, 0 of 230 571 differ, verdict pass | PASS (etendue = `vcal`, bit for bit; both moved with the new default) |
| R1 `DS8` | 33 / 42, mean 0.2581 px, rms 0.2225 px, 0 of 219 494 differ, verdict warn | 33 / 42, mean 0.2024 px, rms 0.1880 px, 0 of 219 494 differ, verdict warn | PASS (the same) |
| T1 exact | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS |
| T1 scatter, gated std / σ | `kuka_1` 0.93–1.10, `DS8` 0.93–1.04 (200 trials) | `kuka_1` 0.94–1.10, `DS8` 0.91–1.07 (200 trials) | PASS (bar 0.85–1.15) |
| T2 (characterisation) | variance factors 2.76 and 36.94 | 3.18 and 52.98: the residuals are smaller, their structure is not, so calibration-rs's view scatter is a larger share | no gate |
| G0.1 wasm parity | 0 mismatches | 0 mismatches (209 570 values, as `main` at `833f234` gives) | PASS |
| G2.1 wasm size (gzip) | 936 597 B (`main` at `833f234`) | 935 404 B (limit 1 572 864; −1 193 B) | PASS |
| G13.1 native rows = the wheel's (1.4.0) | max \|Δ\| 2.2e-13, 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug) | 2.2e-13, 5.6e-13, 1.1e-12; eye_in_hand 9.4e-14 | PASS |
| G5.1, G5.3, G5.3b closed loops | PASS | PASS (the examples' reports above) | PASS |

The real-data numbers are aggregates of the public datasets. The twin's truth is the real run's
result, so T1 and T2 follow R1's new detections; the synthetic reports and gates are as on 1.3.0.

## Not re-run

- The gates that need Blender (G4.4, P5-1b, G24.x, G25.x) and the private real datasets (G24.4,
  G24.5, G25.5), P1 and G20e. `etendue detect`'s corner settings are stated and unchanged, so the
  rendered detections should not move; a replay of a **kept chessboard or PuzzleBoard run** would,
  through its real calibration. Ring-grid and ChArUco runs keep their defaults.
- `parity.py` (G13.1) takes eye-in-hand datasets only, and the wheel's planar initialisation
  refuses rig3_laser_ur5e, as before; those two examples are covered by the byte comparison.

## Procedure

```bash
cargo install vision-calibration-cli --version =1.4.0 --locked --root <scratch>           # vcal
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
