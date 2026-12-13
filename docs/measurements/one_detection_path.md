# One detection path (P26b): etendue detects through calibration-rs

`etendue detect` detects chessboards, ChArUco boards and PuzzleBoards with
`vision-calibration-detect` 1.2.0, through the dataset runner's `detect_target_detail`: the code
and release `etendue real calibrate` detects real images with. calibration-rs has no detector for
a marker board or a PuzzlePole, so those use calib-targets' own detectors at the release
calibration-rs resolves (0.18.0), end to end, with chess-corners' Radon corners. The direct
calib-targets-* 0.16.1 crates are gone: both locks hold one calib-targets (0.18.0) and one
projective-grid (0.15.0).

This record compares detection before and after on the same images, and checks every gate whose
numbers pass through detection.

**Every image here is one of etendue's renders.** Their clean, box-filtered corners suit some
corner detectors better than a real camera's would. The comparisons say which detector is better
on synthetic images, not on real ones.

## When and where

- Measured 2026-12-13, Apple M4 Pro, Blender 5.2.2 (Cycles, Metal).
- After: etendue `793a150` (branch `p26b/one-detection-path`).
- Before: `main` at `c4b4749` plus `f7e225c` (a verbatim move of `features.json`'s types; its
  detection is `main`'s).
- calibration-rs 1.2.0 on both sides. Its `vision-calibration-detect` and
  `vision-calibration-pipeline` subgraphs (219 and 328 packages) are identical in the two
  locks: same versions, same checksums.
- Each scene was rendered once, with the before binary, and both binaries detected the same
  images.

## The print model did not move

calib-targets-print went from 0.16.3 to 0.18.0. `etendue gt` (`gt.json`, `dataset.json`,
`robot_poses.json`) is byte-identical before and after on all seven committed examples:
`closed_loop_ur5e`, `eye_in_hand_ur5e`, `eye_to_hand_ur5e`, `laser_ur5e`,
`laser_scheimpflug_ur5e`, `rig3_laser_ur5e` and `ringgrid_cover_ur5e`. The same holds for G4.4's
five target scenes.

Their render jobs (`job.json`) are byte-identical too. Every target's mesh and print comes out
the same, so the ground truth and the renders do not change.

## Setup

- **P5-1b (the image loop):** `examples/closed_loop_ur5e`, 24 poses × 2 cameras = 48 images,
  a 9 × 6 chessboard, rendered linear at s = 4 with 16 samples (`sensor_linear.json`).
- **G4.4 (every target kind):** the same scene with its board replaced by each printed kind,
  using `g4_4_targets.md`'s scenes and procedure.
  - One change: the PuzzleBoard is printed at the master's origin, not at (31, 57).
    calibration-rs's PuzzleBoard detector reads no other origin, and etendue now refuses a print
    away from it.
  - The pole is 40 side views.
- **CPU-rendered tests:** `crates/etendue-cli/tests/detect_targets.rs`, an exact, area-sampled
  board at several rolls and tilts and under an illumination gradient.

```bash
etendue gt <scene> <scenario> -o DIR
etendue render <scene> <scenario> -o DIR --supersample 4 --samples 16 \
  --sensor examples/closed_loop_ur5e/sensor_linear.json
etendue detect DIR [--corners chess|radon]
etendue calibrate DIR --features DIR/features.json
cargo test --release -p etendue-cli --test detect_targets -- --nocapture   # prints each case
```

## Rendered: detection

Every run found every view: 0 mislabelled, 0 unmatched, 0 off the board. The RMS and max are
measured against the analytic pixel.

| Scene | Before (detector) | RMS / max px | After (detector) | RMS / max px |
|---|---|---|---|---|
| P5-1b chessboard | saddle point (default) | 0.0114–0.0130 / 0.166 | Radon (default) | 0.0578–0.0583 / 0.137 |
| | Radon (`--corners radon`) | 0.0578–0.0583 / 0.137 | ChESS (`--corners chess`) | 0.1350–0.1355 / 0.317 |
| G4.4 chessboard | as P5-1b (the same scene) | | as P5-1b | |
| G4.4 ChArUco | ChESS located by Radon | 0.0579–0.0583 / 0.137 | ChESS (default) | 0.1350–0.1355 / 0.317 |
| | | | Radon (`--corners radon`) | 0.0579–0.0583 / 0.137 |
| G4.4 marker board | ChESS located by Radon | 0.0578–0.0583 / 0.137 | calib-targets 0.18, Radon | 0.0578–0.0583 / 0.137 |
| G4.4 PuzzleBoard | ChESS located by Radon | 0.0572–0.0580 / 0.142 | calibration-rs's default (ChESS) | 0.0931–0.0935 / 0.207 |
| G4.4 PuzzlePole (40 views) | ChESS located by Radon, 4440 corners | 0.0565–0.0616 / 0.854 | calib-targets 0.18, Radon, 4443 corners | 0.0569–0.0616 / 0.854 |

- **Radon gives the same corners on both paths, bit for bit.** The after path's Radon
  detections are identical to the before path's at every point, in all 2592 points of each of
  these:
  - the chessboard;
  - the ChArUco board with `--corners radon`;
  - the marker board.

  On the pole, the 4438 corners both runs found are identical too; the after run finds 5 that
  the before run did not and misses 2 that it found. What changes is only which corner detector a kind uses by default.
- **Chessboard:** the default moves from the saddle point, which calibration-rs does not offer,
  to Radon. The corners are about 5 times farther from the truth (0.058 against 0.012 px), and
  ChESS is 2.3 times farther again.
- **ChArUco:** calibration-rs's ChESS default is 2.3 times farther from the truth than the old
  path, and it biases the principal point (below).
  - Radon would match the old path on these renders.
  - Through calibration-rs, Radon loses boards that ChESS finds on the CPU-rendered tests: no
    board at a 35° roll, 50 of 54 corners at 215°, and a failure under the gradient.
  - The old path ran ChESS for robustness and moved each corner to Radon's position;
    calibration-rs has no such mode. ChArUco therefore keeps calibration-rs's default.
- **PuzzleBoard:** calibration-rs's PuzzleBoard detector refuses a corner-detector override.
  Its default (ChESS) is 1.6 times farther from the truth.

## Rendered: calibration from the detected corners

`etendue calibrate --features`, rig hand-eye. Detected corners are not exact, so the closed-loop
limits (fx ≤ 1e-4 relative, principal point ≤ 0.05 px, hand-eye ≤ 0.01° and 0.05 mm) are for
reference only. This loop's gate (P5-1b) is an open decision (`closed_loop_images.md`).

| Detection | mean reproj. px | fx rel (worst) | cx / cy px (worst) | hand-eye ° / mm |
|---|---|---|---|---|
| P5-1b, before: saddle point | 0.0087 | 3.7e-5 | 0.087 / 0.067 | 0.0014 / 0.021 |
| P5-1b, before: Radon = after: Radon (default) | 0.0527 | 1.9e-4 | 0.453 / 0.012 | 0.0144 / 0.131 |
| P5-1b, after: ChESS | 0.1190 | 1.8e-4 | **1.518** / 0.240 | 0.0360 / 0.055 |
| ChArUco, before: ChESS located by Radon | 0.0527 | 1.9e-4 | 0.441 / 0.013 | 0.0141 / 0.129 |
| ChArUco, after: ChESS (default) | 0.1190 | 1.6e-4 | **1.550** / 0.226 | 0.0360 / 0.045 |
| marker board, before = after | 0.0527 | 1.9e-4 | 0.453 / 0.008 | 0.0144 / 0.129 |
| PuzzleBoard, before: ChESS located by Radon | 0.0526 | 6.2e-5 | 0.900 / 0.087 | 0.0211 / 0.036 |
| PuzzleBoard, after: calibration-rs's default | 0.0837 | 1.5e-4 | 0.324 / 0.078 | 0.0024 / 0.101 |

- The chessboard with Radon calibrates exactly as before (the same corners).
- ChESS on these renders shifts both principal points by about 1.5 px along x, the same on the
  chessboard and the ChArUco board. That is a bias, not noise: the reprojection error only
  doubles. It is the price of ChArUco's default here.
- The PuzzleBoard's numbers move both ways (cx better, hand-eye translation worse). With the
  views tilted only 8–25° from the board's normal, the principal point is the weakest quantity
  at any of these noise levels.

## CPU-rendered tests (`detect_targets`)

Per case: points found / RMS / max px against the truth.

| Case | Before | After |
|---|---|---|
| chessboard at 0°, 90°, 180°, 270° | 54 / 0 / 0 | 54 / 0 / 0 |
| chessboard at 12°, 105°, 200°, 290° | 54 / 0.011–0.023 / ≤ 0.041 (saddle point) | 54 / 0.040–0.073 / ≤ 0.118 (Radon) |
| chessboard under a gradient | 54 / 0.0139 / 0.023 | 54 / 0.0073 / 0.014 |
| ChArUco, 7 poses | 54 / 0–0.075 / ≤ 0.127 | 54 / 0–0.208 / ≤ 0.307 |
| ChArUco under a gradient | 54 / 0.041 / 0.070 | 54 / 0.163 / 0.283 |
| marker board, 7 poses | 54 / 0–0.075 / ≤ 0.132 | unchanged, to the bit |
| marker board under a gradient | 54 / 0.045 / 0.085 | **51** / 0.045 / 0.085 (Radon's pass misses 3 corners on the dim side that ChESS found) |
| PuzzleBoard, 7 poses | 99 / 0–0.075 / ≤ 0.135 (origin 31, 57) | 99 / 0–0.105 / ≤ 0.214 (origin 0, 0) |
| PuzzleBoard under a gradient | 99 / 0.043 / 0.074 | 99 / 0.111 / 0.198 |
| PuzzlePole at 3 azimuths | 91–102 / 0.087–0.098 / ≤ 0.198 | 100–104 / 0.090–0.097 / ≤ 0.198 |

The test's limit on a planar board's worst corner was 0.25 px. ChArUco is now held to 0.35 px,
because its corners come from calibration-rs's ChESS default (worst 0.31 px). This is a test
bound, not a gate. Every other bound is unchanged.

## Gates that pass through detection

| Gate | Detects with | Result |
|---|---|---|
| G4.4 every target kind (characterisation) | `etendue detect` | every kind found in every view, 0 mislabelled; per-kind accuracy above. No pass bar |
| P5-1b image loop / P5-1c | `etendue detect` | the default chessboard detector moves from the saddle point to Radon: 0.058 px, the calibration of the Radon row of `p5_1c_saddle_point.md` exactly. Its gate is an open decision |
| G5.2 laser stripe width, G5.3's image level | `etendue detect`'s laser extractor; its board corners | the extractor is unchanged (it takes only calibration-rs's `GrayImageView`), so G5.2 does not move. G5.3's image level (a characterisation) was measured with Radon on the chessboard, which is the default again, with corners identical to the bit (above). Not re-rendered |
| G24.4 `kuka_1` (public) | calibration-rs (`etendue real`) | `etendue real calibrate kuka_1`: `config.json`, `result.json` and `report.json` are byte-identical before and after (verdict pass). The replay draws its chessboard through `etendue_synth::board`, whose output is byte-identical (above), and detects through calibration-rs's unchanged subgraph. **PASS, unchanged** (`g24_4_replay_closure.md`); not re-rendered |
| G24.3 cover convergence, ring-grid print | calibration-rs (`dataset_runner::detect_target`) | the same code, unchanged |
| G25.2, G25.3, G25.4, G25.6 | calibration-rs (`dataset_runner::detect_target`, in `tests/g25/detect.rs`, `g25_4_blender.rs`, `g25_6_blur_shift.rs`) | already detected through calibration-rs; unchanged |
| R1, T1, P1, G20e | calibration-rs (`etendue real`) | unchanged: the same subgraph. R1's run on `kuka_1` is byte-identical (above) |
| G0.1 wasm parity | (lock change) | **PASS**, 0 bit mismatches over 219 176 values |
| G2.1 wasm size | (lock change) | **PASS**, 927 502 B gzip -9, 1 603 B less than `calibration_rs_1_2_0.md`'s 929 105 B (limit 1 572 864) |

No gate fails, and none was changed.

## What changes for users

- `--corners` takes `chess` or `radon`; `saddle_point` is gone. The saddle point is the most
  accurate on these renders (0.012 px), but calibration-rs does not offer it.
- A printed PuzzleBoard must be at the master's origin.
- The default ChArUco and PuzzleBoard detections are 1.6–2.3 times farther from the truth on
  renders. A ChArUco board's principal point moves by about 1.5 px.
- `features.json`'s `detector` string names calibration-rs's release and its `[detector]`
  section. A view's `reason` is calibration-rs's.
