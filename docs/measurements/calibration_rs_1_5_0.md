# calibration-rs 1.5.0: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.4.0 | **=1.5.0** | crates.io |
| `vision-geometry` (transitive, through calibration-rs) | 1.4.0 | 1.5.0 | crates.io |
| `vision-calibration` wheel | 1.4.0 | 1.5.0 | PyPI, used by `tools/closed-loop` |
| detector stack (calib-targets 0.18.0, projective-grid 0.15.0, ringgrid 0.19.3, chess-corners 2.1.1) | unchanged | unchanged | etendue's exact pins stay: `vision-calibration-detect` 1.5.0 asks for the same versions |

1.5.0 adds two things (calibration-rs #532, #533) and changes no default:

- **A laser line that scatters on the pattern under a cover** (`LaserScatter::Pattern`,
  `laser_scatter = "pattern"`), which needs the apex of each laser's fan in its camera's frame
  (metres): the laserline device's `laser_apex`, the rig laserline device's `laser_apexes_cam`,
  the joint rig hand-eye laser workflow's `laserline.laser_apexes_cam`. A laser workflow with a
  cover now requires `laser_scatter` (etendue already stated `cover_top`).
- **A stated cover in the single-camera hand-eye workflow** (`SingleCamHandeyeConfig.target`;
  an estimated thickness is refused there, as on the laserline device).

Both locks move the same 7 packages, and nothing else. The wasm graph still has no `getrandom`.

## What changed for etendue

- **`etendue calibrate`** gives each laser workflow the dataset's laser scatter
  (`gt.json`'s `target.laser_scatter`; absent, the top face) and, for `pattern`, the ground
  truth's `camera_apexes` of each camera's own laser (`calibrate::cover::pattern_apexes`). The
  apexes are the laser's origin in the camera's projection frame, the frame of its
  `camera_planes`, which is the frame calibration-rs's apex is in (its `laserline` factor moves
  the apex by the camera-to-target pose, `optim::factors::laserline`): the CI test
  `laser_scatter` checks each apex lies on its true plane within 1e-12 m and that the planes then
  close on the truth. The note on a `pattern` dataset is printed under `--cover-model none` only.
- **The single-camera hand-eye** workflow is given the dataset's cover (stated; under
  `estimate` it holds the stated one, as the laserline device does), and so is a triangulation
  head's hand-eye stage, which copies the device's. `etendue real replay` of a single-camera
  hand-eye run takes `--cover-model stated` (and refuses `estimate`), as does the studio.
- **A real run** is calibrated from its manifest and `--config` as before: calibration-rs reads
  `target_cover.laser_scatter` from the manifest and the apexes from the config (both pass
  etendue's strict check). etendue has no apex of its own to give a real run: a station's
  emitter position is chosen, not measured (`real::station::lasers`), and a twin's ground truth
  records none.
- **Runs kept with 1.4.0.** The detection cache is keyed by the release, so `real replay` and
  `real twin` refuse such a run with `OtherCalibrationRs`. Calibrate it again; R1 shows the
  numbers do not move.
- **Schemas.** None moves (`cargo xtask emit-schemas --check` and etendue-cli's `schemas` test).

## When and where

- Measured 2026-12-17 on an Apple M4 Pro, macOS 27.2.1, with rustc 1.95.0, bun 1.4.2 and
  node 24.20. Other programs were running.
- etendue branch `deps/calibration-rs-1.5.0`: the bump at commit `6c562d7`, then the wiring
  above, on `main` at `9410983`.
- Compared with `main` at `9410983` (calibration-rs 1.4.0), built in the same checkout.
- R1's `vcal` comes from `cargo install vision-calibration-cli --version =1.5.0 --locked`, into a
  scratch root.
- `kuka_1` and `DS8` are calibration-rs's public samples (`vcal sample fetch`).

## Reports, 1.4.0 against 1.5.0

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
| ringgrid_cover_ur5e | **changed** | not run | **PASS** (was FAIL): its single-camera hand-eye now models the cover. 1.4.0: mean reprojection 1.1e-3 px, fx 1.05e-4, cx 0.135 px, hand-eye 0.016° and 0.18 mm, closed loop FAIL. 1.5.0: mean reprojection 1.3e-7 px, fx 7.8e-10, cx 7.3e-5 px, hand-eye 1.7e-6° and 3.0e-5 mm, closed loop PASS. CI now calibrates it. |

The covered laser cells are in [laser_ink_layer_scatter.md](laser_ink_layer_scatter.md) (dated
section of 2026-12-17): G5.3 now passes on a `pattern` dataset (the example rig: laser normal
≤ 4.1e-6°, distance ≤ 3.8e-5 mm, triangulated max ≤ 8.0e-5 mm; it failed on 1.4.0 at 0.011°,
0.19 mm and 1.0 mm rms).

## Gates

| Gate | 1.4.0 (record) | 1.5.0 | Result |
|---|---|---|---|
| R1 `kuka_1` | 30 / 30, mean 0.1237 px, rms 0.0976 px, 0 of 230 571 differ, verdict pass | 30 / 30, mean 0.1237 px, rms 0.0976 px, 0 of 230 571 differ, verdict pass | PASS (etendue = `vcal`, bit for bit; unchanged) |
| R1 `DS8` | 33 / 42, mean 0.2024 px, rms 0.1880 px, 0 of 219 494 differ, verdict warn | 33 / 42, mean 0.2024 px, rms 0.1880 px, 0 of 219 494 differ, verdict warn | PASS (the same) |
| T1 exact | PASS; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS |
| T1 scatter, gated std / σ | `kuka_1` 0.94–1.10, `DS8` 0.91–1.07 (200 trials) | `kuka_1` 0.94–1.10, `DS8` 0.91–1.07 (200 trials) | PASS (bar 0.85–1.15) |
| T2 (characterisation) | variance factors 3.18 and 52.98 | 3.18 and 52.98 | no gate |
| G0.1 wasm parity | 0 mismatches (305 912 values) | 0 mismatches, 305 912 values | PASS |
| G2.1 wasm size (gzip) | 978 359 B (`main` at `9410983`) | 978 344 B (limit 1 572 864; −15 B) | PASS |
| G13.1 native rows = the wheel's (1.5.0) | max \|Δ\| 2.2e-13, 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug); eye_in_hand 9.4e-14 | 2.2e-13, 5.6e-13, 1.1e-12; eye_in_hand 9.4e-14 | PASS |
| G5.1, G5.3, G5.3b closed loops | PASS | PASS (the examples' reports above) | PASS |
| G5.3 on a `pattern` dataset (`laser_scatter` test) | FAIL by the top-face bias (characterised) | PASS | the new model |

The real-data numbers are aggregates of the public datasets.

## Not re-run

- The gates that need Blender (G4.4, P5-1b, G24.x, G25.x, G27.2) and the private real datasets
  (G24.4, G24.5, G25.5), P1 and G20e. Detections do not move (R1 is bit-identical), and no
  default changed, so they should not; a replay of a single-camera hand-eye run over a cover is
  new (it was refused).
- `parity.py` (G13.1) takes eye-in-hand datasets only, and the wheel's planar initialisation
  refuses rig3_laser_ur5e, as before; those two examples are covered by the byte comparison.

## Procedure

```bash
cargo install vision-calibration-cli --version =1.5.0 --locked --root <scratch>           # vcal
VCAL=<scratch>/bin/vcal cargo test --release -p etendue-cli --test r1 -- --ignored --nocapture   # R1
cargo test --release -p etendue-cli --test t1 -- --ignored --nocapture                     # T1, T2
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # the examples, each build
etendue calibrate ds/<e> -o <v>/<e>.exact.json
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
cargo test -p etendue-cli --test laser_scatter --test calibrate_cover -- --nocapture         # G5.3 under a cover
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
```
