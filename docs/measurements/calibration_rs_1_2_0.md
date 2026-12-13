# calibration-rs 1.2.0: gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*`, `vision-geometry` | =1.1.0 | **=1.2.0** | crates.io |
| `vision-calibration` wheel | 1.1.0 | 1.2.0 | PyPI, used by `tools/closed-loop` |
| calib-targets (calibration-rs's detectors, 8 crates) | 0.17.0 | 0.18.0 | detector stack, nalgebra 0.35 |
| projective-grid (calibration-rs's detectors) | 0.14.6 | 0.15.0 | detector stack, nalgebra 0.35 |
| ringgrid | 0.19.2 | 0.19.3 | detector stack, nalgebra 0.35 |
| chess-corners, chess-corners-core, box-image-pyramid | 2.1.0 | 2.1.1 | detector stack |

calibration-rs 1.2.0 is tag `v1.2.0`, commit `0c7aa61dd08fbe399a526b6cf225bc73afe6be8d`. etendue's
own calib-targets requirements stay at 0.16.1, on projective-grid 0.14.6, so the tree now holds
two projective-grids as it holds two calib-targets; the detector stack is on nalgebra 0.35, the
solvers on 0.34.2. The wasm graph still has no `getrandom`. The shell's lock moves the same 20
packages as the root lock, and nothing else.

## When and where

- Measured 2026-12-13, Apple M4 Pro, macOS 27.2, rustc 1.95.0, bun 1.4.2, node 24.20, with
  another job's builds and Blender renders on the machine (run times are of a loaded machine).
- etendue branch `p26a/calibration-rs-1.2`, commit `d569a71` (on `main` at `e2e61ce`). It is
  compared with `main` at `e2e61ce` (calibration-rs 1.1.0), built from a `git archive` of it. R1's
  and G20e's `vcal` is `cargo install vision-calibration-cli --version =1.2.0 --locked`, into a
  scratch root. `kuka_1` and `DS8` come from `vcal sample fetch`.

## What changed for etendue

- **Detection cache keys.** 1.2.0 keys a detection by the calibration-rs release too, so a run
  kept with 1.1.0 never hits under 1.2.0. `real replay` and `real twin` read a kept run's cache
  read-only and found nothing, and said "the images changed". A real run's report now records the
  release (`real.calibration_rs`, from `etendue_cli::calibrate::CALIBRATION_RS`, which
  `check-layering` holds equal to the pin), and a run of another release, or one that records
  none and whose cache misses, is a typed `OtherCalibrationRs`: calibrate it again. A 1.1.0 run of
  the three-camera rig, replayed: refused with that message.
- **The distortion-aware ring-grid pass** (`detector.ringgrid.distortion_aware = {}`) is a
  manifest key in calibration-rs (`DatasetSpec.detector`), which `vcal run --config` does not
  take. `etendue real calibrate --config` takes a `detector` table and lays it over the
  manifest's detector settings, through `strict` on calibration-rs's `DetectorSpec`; it is
  refused on a target that is not a ring grid. The replay carries it (a laser run's too, with the
  `handeye` part), measures each camera's detections through the lens the result used, and the
  report and the CLI give the first pass (`real.first_pass`, `replay_report.json`'s
  `first_pass`). The twin refuses such a run. The replay rebuilds a run's views from its plain
  detections and checks them against the images its result used (the export's
  `diagnostics.image_manifest`), so a distortion-aware run whose second detection kept other
  views is refused (`DistortionAwareViews`) instead of replaying the plain set. `real import`
  refuses a manifest that sets the option, with what to do. G24.4 off and on: below.
- **`strict`'s test**: 1.2.0's laserline device reads `target.cover` (the stated cover), so the
  key passes there now.
- **Schemas**: `calibration_run`, `kept_runs` and `replay_report` gain the release and the first
  pass; the studio's TS types follow.
- **`cargo xtask check-layering`** no longer re-resolves `Cargo.lock` (`cargo metadata --locked`;
  the `cargo xtask` alias is `cargo run --locked`). It used to, which is how a lock written under
  a `--config` patch got rewritten, and how the detector stack could be dragged back. It now fails
  when part of the detector stack resolves onto the solvers' nalgebra, naming the recipe. The
  CLAUDE.md recipe (`cargo update -p nalgebra@0.35.0 --precise 0.34.2`, then `-p
  projective-grid`) no longer works with two projective-grids in the tree; `cargo update -p
  nalgebra@0.34.2` restores the lock exactly (checked on a lock edited to drag calib-targets 0.18
  and projective-grid 0.15 onto 0.34.2, which `--locked` accepts and the check now refuses).

## Reports, 1.1.0 against 1.2.0

`etendue calibrate` on the six examples' ground truth (exact, then 0.5 px noise, seed 3,
2 trials). The ground truth is the same from both builds, byte for byte.

| Example | Exact | Noisy | Verdicts |
|---|---|---|---|
| closed_loop_ur5e | byte-identical | byte-identical | PASS, same |
| eye_in_hand_ur5e | byte-identical | byte-identical | PASS, same |
| eye_to_hand_ur5e | byte-identical | byte-identical | PASS, same |
| laser_ur5e | byte-identical | byte-identical | PASS, same |
| laser_scheimpflug_ur5e | byte-identical | byte-identical | PASS, same |
| rig3_laser_ur5e | byte-identical | byte-identical | PASS, same |

`ringgrid_cover_ur5e` (the seventh example, a covered ring grid not calibrated in CI) gives the
same report from both builds too. 1.2.0's changes are in ring-grid detection, the opt-in pass, the
laserline device's cover, and the Scheimpflug rig and single-camera hand-eye initialisations; none
moves an analytic example.

## Gates

| Gate | 1.1.0 (record) | 1.2.0 | Result |
|---|---|---|---|
| R1 `kuka_1` | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 571 differ, verdict pass | 30 / 30, mean 0.1347 px, rms 0.1077 px, 0 of 230 571 differ, verdict pass | PASS |
| R1 `DS8` | 33 / 42, mean 0.2581 px, rms 0.2225 px, 0 of 219 494 differ, verdict warn | 33 / 42, mean 0.2581 px, rms 0.2225 px, 0 of 219 494 differ, verdict warn | PASS |
| T1 exact | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm (limit 0.05) | PASS on both; worst gated row `DS8` hand-eye translation 3.6e-5 mm | PASS |
| T1 scatter, gated std / σ | `kuka_1` 0.93–1.10, `DS8` 0.93–1.04 (200 trials) | `kuka_1` 0.93–1.10, `DS8` 0.93–1.04 (200 trials) | PASS (bar 0.85–1.15) |
| P1 (characterisation), planner / split-half | `kuka_1` 0.837; `DS8` 0.537 | `kuka_1` 0.837 (view scatter 2.76); `DS8` 0.537 (view scatter 36.94), unchanged | not a gate |
| G20e (Rust part, `VCAL` set) | identical | real run, twin report and returned report identical; etendue's `result.json` and `vcal run`'s `calibration.json` read back as the calibration, on both | PASS |
| G0.1 wasm parity | 0 mismatches (219 176 values) | 0 mismatches (219 176 values) | PASS |
| G2.1 wasm size (gzip) | 926 412 B on `main` ([p25a_rerun](p25a_rerun.md)) | 929 105 B (limit 1 572 864; +2 693 B) | PASS |
| G5.1, G5.3, G5.3b closed loops | PASS | PASS (the examples' reports above) | PASS |
| G13.1 native rows = the wheel's (1.2.0) | max \|Δ\| 2.2e-13, 1.6e-13 (`--camera`), 5.6e-13 (laser), 1.1e-12 (laser_scheimpflug) | 2.2e-13, 1.6e-13, 5.6e-13, 1.1e-12 | PASS |
| G24.4 three-camera rig, large rings (ii) | FAIL (0.293 mm, 0.0081°) | off FAIL (0.292 mm, 0.0077°); distortion-aware FAIL (0.123 mm, 0.0167°) | FAIL |
| G24.4 three-camera rig, small rings (ii) | FAIL (0.059 mm, 0.0181°) | off FAIL (0.059 mm, 0.0181°); distortion-aware FAIL (0.020 mm, 0.0149°) | FAIL |
| G24.4 six-camera tilted rig, coded ring grid (ii) | PASS (0.066 mm, 0.0037°) | off PASS (0.067 mm, 0.0039°); distortion-aware PASS (0.014 mm, 0.0066°) | PASS |

The real-data numbers are aggregates of the public datasets. The real calibrations of the
three-camera rig's two targets are the same on 1.2.0 as on 1.1.0 in every number (the export's
image root aside); the six-camera tilted rig's coded dataset moves a little (14 954 points, mean
0.1333 px, against 14 988 and 0.1339 px). G24.4's full rows, off and on, with the run times:
[g24_4_replay_closure.md](g24_4_replay_closure.md#2026-12-13-calibration-rs-120-the-distortion-aware-ring-grid-pass-off-and-on).
With the option the gated hand-eye rotation gets worse on two of the three datasets; it is
carried by the reference camera's principal point (the rig's frame is that camera's, and its
principal-point error δc turns the rig by δc/f): removed, 0.0015–0.0031° is left in every row,
off and on. The record gives both, and the verdicts as measured.

T2 (printed by T1) reads as on 1.1.0: `kuka_1`'s real σ / twin std 1.51–1.78 and the
view-scatter variance factor 2.76; `DS8`'s variance factor 36.94.

## Checks

The checks block of `CONTRIBUTING.md`, on this commit:
- `cargo fmt --check`, `cargo clippy --workspace --all-targets -D warnings`, `cargo doc`
  (`-D warnings`), wasm32 clippy: clean.
- `cargo test --workspace --locked`: 436 passed, 0 failed, 22 ignored.
- `--all-features` clippy and tests per crate (optics, core, scene, kinematics, synth): clean,
  pass.
- `cargo xtask check-layering` (both manifests), `emit-schemas --check`, `check-file-size`: pass;
  `cargo test -p xtask`: 4 passed (the dragged-back stack's test among them).
- The shell: clippy clean; tests 27 passed, 0 failed, 5 ignored.
- Web: generate:types:check, check:deps, typecheck, lint, format:check, unit tests (studio 140
  passed, 1 skipped; book demos 10 passed) and build pass. Studio e2e: 57 passed, 1 skipped (the
  P22a image test, which needs the git-ignored robot meshes), 2 failed: the Optics workspace's
  slider-drag tests (G23.1's Optics drag and the laser-head design) timed out at 60 s on a machine
  at load 40–64, again when re-run alone; nothing in this change touches the Optics workspace or
  the wasm kernel (G0.1 bit-exact), and CI's `web` job runs the whole e2e suite green on this
  commit. The book demos' build,
  `mdbook build` and their e2e (11) pass.
- The Blender script's tests (11) and `tools/closed-loop`'s (7, on the 1.2.0 wheel) pass.

## Procedure

```bash
cargo install vision-calibration-cli --version =1.2.0 --locked --root <scratch>           # vcal
VCAL=<scratch>/bin/vcal cargo test --release -p etendue-cli --test r1 -- --ignored --nocapture   # R1
cargo test --release -p etendue-cli --test t1 -- --ignored --nocapture                     # T1, T2
cargo test --release -p etendue-cli --test p1 -- --ignored --nocapture                     # P1
VCAL=<scratch>/bin/vcal cargo test --manifest-path web/apps/studio/src-tauri/Cargo.toml g20e -- --ignored --nocapture   # G20e
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # the examples, each build
etendue calibrate ds/<e> -o <v>/<e>.exact.json
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
# G24.4, the three-camera rig's targets (ids and configuration changes in the git-ignored local/)
etendue real calibrate <rig> --config <changes> -o runs/<rig>
etendue real replay runs/<rig> --cell examples/cell_closure.json -o replay/<rig>
ETENDUE_REPLAY_OUT=replay/<rig> ETENDUE_REPLAY_RUN=runs/<rig> ETENDUE_REPLAY_FRESH=1 ETENDUE_REPLAY_TAG=off \
  cargo test --release -p etendue-cli --lib replay::recalibrate -- --ignored --nocapture
ETENDUE_REPLAY_OUT=replay/<rig> ETENDUE_REPLAY_RUN=runs/<rig> ETENDUE_REPLAY_FRESH=1 ETENDUE_REPLAY_TAG=on \
  ETENDUE_REPLAY_DETECTOR='{"ringgrid":{"distortion_aware":{}}}' \
  cargo test --release -p etendue-cli --lib replay::recalibrate -- --ignored --nocapture
```
