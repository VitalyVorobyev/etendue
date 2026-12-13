# One detection path (P26b): etendue detects through calibration-rs

`etendue detect` now detects chessboards, ChArUco boards and PuzzleBoards with
`vision-calibration-detect` 1.3.0. It goes through the dataset runner's `detect_target_detail`,
the same code and release that `etendue real calibrate` uses on real images.

calibration-rs has no detector for a marker board or a PuzzlePole. Those two use calib-targets'
own detectors, at the release calibration-rs resolves (0.18.0). So does a ChArUco board printed with
a marker border other than 1 bit, which calibration-rs's ChArUco target cannot state (below).

Every kind takes the same corner settings, calibration-rs 1.3.0's `[detector.chess_corners]`:

| `--corners` | Corners found by | Corners placed by |
|---|---|---|
| `chess` | ChESS | ChESS |
| `radon` | Radon | Radon |
| `saddle_point` | ChESS | the saddle-point refiner |
| `radon_locator` | ChESS | Radon |

The direct calib-targets-* 0.16.1 crates are gone. Both locks now hold one calib-targets (0.18.0)
and one projective-grid (0.15.0).

This record compares detection before and after on the same images. It also checks every gate
whose numbers pass through detection.

**Every image here is one of etendue's renders.** Their clean, box-filtered corners suit some
corner settings better than a real camera's would. The comparisons say which setting is better on
synthetic images, not on real ones.

## When and where

- Measured 2026-12-13 on an Apple M4 Pro with Blender 5.2.2 (Cycles, Metal). Another job's builds
  were running on the machine.
- **Before:** `main` at `42a42bd`, with etendue's own detector stack (calib-targets 0.16.1) and
  calibration-rs 1.2.0.
- **After:** branch `p26b/one-detection-path`, commit `917a392`, on calibration-rs 1.3.0
  ([calibration_rs_1_3_0.md](calibration_rs_1_3_0.md)).
- Each scene was rendered once, with the before binary. Both binaries detected the same images.
- **Review fixes:** commit `c1ad4dd` (the ChArUco marker border, calibration-rs's Radon-locator
  rule, the recorded calib-targets), checked against `bb77d66` (below).

## The print model did not move

calib-targets-print went from 0.16.3 to 0.18.0. `etendue gt` output is byte-identical before and
after:
- files: `gt.json`, `dataset.json`, `robot_poses.json`;
- scenes: the seven committed examples (`closed_loop_ur5e`, `eye_in_hand_ur5e`, `eye_to_hand_ur5e`,
  `laser_ur5e`, `laser_scheimpflug_ur5e`, `rig3_laser_ur5e`, `ringgrid_cover_ur5e`) and G4.4's five
  target scenes.

The render jobs (`job.json`) of those scenes are byte-identical too.

## Setup

- **P5-1b (the image loop):** `examples/closed_loop_ur5e`.
  - 24 poses × 2 cameras = 48 images of a 9 × 6 chessboard.
  - Rendered linear at s = 4 with 16 samples (`sensor_linear.json`).
- **G4.4 (every target kind):** the same scene with its board replaced by each printed kind, using
  `g4_4_targets.md`'s scenes and procedure.
  - The PuzzleBoard is at the master's origin, as in G4.4.
  - The pole is seen in 40 side views.
- **CPU-rendered tests:** `crates/etendue-cli/tests/detect_targets.rs`.
  - Each case is an exact, area-sampled board at several rolls and tilts, or under an illumination
    gradient.
  - The PuzzleBoard there is cut from the master at row 31, column 57, which calibration-rs 1.3.0
    reads (`origin_row`/`origin_col`).

```bash
etendue gt <scene> <scenario> -o DIR
etendue render <scene> <scenario> -o DIR --supersample 4 --samples 16 \
  --sensor examples/closed_loop_ur5e/sensor_linear.json
etendue detect DIR [--corners saddle_point|radon_locator|radon|chess]
etendue calibrate DIR --features DIR/features.json
cargo test --release -p etendue-cli --test detect_targets -- --nocapture --test-threads 1   # prints each case
```

## Rendered: detection with the default settings

Every run found every view, with 0 mislabelled, 0 unmatched and 0 off the board. RMS and max are
measured against the analytic pixel.

| Scene | Before: default | RMS / max px | After: default | RMS / max px | Corners |
|---|---|---|---|---|---|
| P5-1b chessboard | ChESS + saddle point | 0.0114–0.0130 / 0.166 | `saddle_point` | 0.0114–0.0130 / 0.166 | **identical** (2592 of 2592) |
| G4.4 chessboard | as P5-1b (the same scene) | | | | identical |
| G4.4 ChArUco | ChESS located by Radon | 0.0579–0.0583 / 0.137 | `radon_locator` | 0.0579–0.0583 / 0.137 | **identical** (2592) |
| G4.4 marker board | ChESS located by Radon | 0.0578–0.0583 / 0.137 | `radon_locator` | 0.0578–0.0583 / 0.137 | **identical** (2592) |
| G4.4 PuzzleBoard | ChESS located by Radon | 0.0572–0.0580 / 0.142 | `saddle_point` (new default) | **0.0110–0.0112 / 0.035** | 4752 of 4752 found |
| | | | `radon_locator` (the old setting) | 0.0572–0.0580 / 0.142 | **identical** (4752) |
| G4.4 PuzzlePole | ChESS located by Radon | 0.0565–0.0616 / 0.854 | `radon_locator` | 0.0565–0.0616 / 0.854 | **identical** (4440) |

Each kind's old setting, run through the new path, gives the old corners bit for bit at every
point. The one default that changed is the PuzzleBoard's: about five times nearer the truth.

### Every setting on the renders (after)

| Scene | `saddle_point` | `radon_locator` | `radon` | `chess` |
|---|---|---|---|---|
| chessboard | **0.011–0.013** | 0.058 | 0.058 | 0.135 |
| ChArUco | 0.012–0.013 | **0.058** | 0.058 | 0.135 |
| marker board | 0.011–0.013 | **0.058** | 0.058 | 0.135 |
| PuzzleBoard | **0.011** | 0.057–0.058 | 0.057–0.058 | 0.093 |
| PuzzlePole | 0.022–0.023, max 0.48, 4449 corners | **0.057–0.062**, max 0.85, 4440 | the same, 4443 | 0.189–0.194, max 1.47 |

Bold marks each kind's default; values are RMS px.

- **The saddle point is the most accurate setting on every planar kind here.**
  - ChArUco and the marker board keep the Radon locator, their previous default, although the
    saddle point is about five times nearer the truth on these renders and passes every
    CPU-rendered test on them (below). Renders are not evidence for real data: on a real ChArUco
    rig (a private six-camera rig; aggregates only) the ranking reverses, with reprojection RMS
    0.52 px with the Radon locator, which keeps 39 % of the features, against 0.82 px with the
    saddle point. The default is under study in calibration-rs.
  - On the PuzzlePole the saddle point fails the CPU-rendered test: 3 grazing corners are more
    than 1.5 px off.
- **The Radon locator's `on_unmatched`** was measured both ways: `drop` (calibration-rs's default)
  and `keep_chess`.
  - Both give the same corners, bit for bit, on every render and every CPU-rendered case: every
    ChESS corner here has a Radon corner within 1 px.
  - So it stays `drop`, the old glue's behaviour: an unlocated corner was dropped.

## Rendered: calibration from the detected corners

`etendue calibrate --features`, rig hand-eye. Detected corners are not exact, so the closed-loop
limits are for reference only: fx ≤ 1e-4 relative, principal point ≤ 0.05 px, hand-eye ≤ 0.01° and
0.05 mm. This loop's gate (P5-1b) is an open decision (`closed_loop_images.md`).

| Detection | mean reproj. px | fx rel (worst) | cx / cy px (worst) | hand-eye ° / mm | before vs after |
|---|---|---|---|---|---|
| P5-1b, saddle point | 0.0087 | 3.5e-5 | 0.086 / 0.068 | 0.0015 / 0.021 | **byte-identical reports** |
| ChArUco, Radon locator | 0.0527 | 1.9e-4 | 0.442 / 0.012 | 0.0141 / 0.129 | byte-identical |
| marker board, Radon locator | 0.0527 | 1.9e-4 | 0.453 / 0.008 | 0.0144 / 0.130 | byte-identical |
| PuzzleBoard, Radon locator (before's default) | 0.0526 | 6.2e-5 | 0.899 / 0.086 | 0.0211 / 0.036 | byte-identical |
| PuzzleBoard, saddle point (after's default) | 0.0097 | 3.8e-5 | 0.157 / 0.076 | 0.0027 / 0.012 | better |
| ChArUco, saddle point (not a default) | 0.0087 | 3.3e-5 | 0.084 / 0.070 | 0.0016 / 0.019 | — |
| marker board, saddle point (not a default) | 0.0086 | 3.4e-5 | 0.089 / 0.067 | 0.0011 / 0.020 | — |

"Before vs after" compares a binary on calibration-rs 1.2.0 with one on 1.3.0. On identical
corners they give identical reports.

## CPU-rendered tests (`detect_targets`)

All 37 cases give the same points, RMS and max as `main` with two exceptions; the 14 wide-border
ChArUco cases are new (above). The ChArUco test's
worst-corner limit is back to 0.25 px; no ChArUco corner exceeds 0.127 px.

| Case | Before | After |
|---|---|---|
| PuzzlePole at azimuth 2 | 102 corners, 0.0908 / 0.192 px | 104 corners, 0.0900 / 0.192 px (calib-targets 0.18's pole detector) |
| PuzzleBoard (origin 31, 57), 7 poses and the gradient | 99 / 0–0.075 / ≤ 0.135 px (ChESS located by Radon) | 99 / 0–0.039 / ≤ 0.065 px (saddle point) |

With `--corners radon_locator`, the PuzzleBoard cases are those of `main` to the bit.

## Gates that pass through detection

| Gate | Detects with | Result |
|---|---|---|
| G4.4 every target kind (characterisation) | `etendue detect` | every kind found in every view, 0 mislabelled; per-kind accuracy above. No pass bar |
| P5-1b image loop / P5-1c | `etendue detect` | the chessboard's corners and calibration are those of `main`, byte for byte. Its gate is an open decision |
| G5.2 laser stripe width, G5.3's image level | `etendue detect`'s laser extractor; its board corners | the extractor is unchanged (it takes only calibration-rs's `GrayImageView`). The board corners are those of `main` (the chessboard row above). Not re-rendered |
| G24.4 `kuka_1` (public) | calibration-rs (`etendue real`) | the real calibration is the same on 1.3.0 (R1: 30 / 30 views, mean 0.1347 px, rms 0.1077 px, as on 1.2.0). The replay draws its chessboard through `etendue_synth::board`, whose output is byte-identical. **PASS, unchanged** (`g24_4_replay_closure.md`); not re-rendered. A run kept with 1.2.0 must be calibrated again (`OtherCalibrationRs`) |
| G24.3, ring-grid print, G25.2, G25.3, G25.4, G25.6 | calibration-rs (`dataset_runner::detect_target`) | already detected through calibration-rs; 1.3.0 changes no default |
| R1, T1, G0.1, G2.1 | — | re-run in [calibration_rs_1_3_0.md](calibration_rs_1_3_0.md): PASS, numbers unchanged |

No gate fails, and none was changed.

## The review fixes leave the corners as they were

`c1ad4dd` makes etendue's own corner pass (the marker board's, the PuzzlePole's, and a wide-border
ChArUco board's) follow calibration-rs's rules: a Radon corner places one ChESS corner only, the
nearest, and the saddle point states its rejected-corner rule and defaults. To check that this
moves no corner, G4.4's marker board and PuzzlePole were rendered again (on the CPU this time; the
GPU was busy) and detected with `bb77d66` and with `c1ad4dd`, in every setting:

| Scene | `radon_locator` (default) | `saddle_point` | `radon` | `chess` |
|---|---|---|---|---|
| marker board | 2592 of 2592 identical | 2592 identical | 2592 identical | 2592 identical |
| PuzzlePole | 4440 of 4440 identical | 4452 identical | 4443 identical | 4439 identical |

The default rows reproduce the GPU renders' numbers above (marker board 0.0578–0.0583 / 0.137 px,
PuzzlePole 0.0565–0.0616 / 0.854 px, 4440 corners). `bb77d66` gave `main`'s corners bit for bit on
those, so the bit-identity table above still holds. The CPU-rendered tests are unchanged, case for
case.

Two tests were added:
- `front::tests::the_radon_locator_matches_calibration_rs_s`: on one CPU-rendered chessboard (10 × 7
  squares, rolled 12°, with noise), etendue's pass places exactly the corners calibration-rs's
  `radon_locator` reports (54 on the board) and drops exactly the ones it reports `unlocated` (77).
- `labels_a_charuco_board_with_a_wide_marker_border`: 2- and 3-bit marker borders, all labels right
  in all 7 views, with the 1-bit board's numbers to the digit. Read with a 1-bit border, as
  calibration-rs's target reads every ChArUco board, the 3-bit print is not found once the board
  turns. The 2-bit print is still found that way on these clean images.

## Differences from the old code that remain

- **calibration-rs's Radon locator** gives each Radon corner to one ChESS corner only. The old
  glue let two ChESS corners share one Radon corner. No image here shows the difference. etendue's
  own pass (calibration-rs's is internal to its detectors) now follows the same rule, on
  calibration-rs's default distance (1 px) and floor (0.05).
- **calibration-rs's saddle point** keeps a corner whose fit it rejects at its ChESS position. On
  these images that gives the old corners bit for bit.
- **The PuzzlePole** finds 2 more corners on one CPU-rendered view (calib-targets 0.18).

## What calibration-rs still lacks

etendue detects around each gap with calib-targets, at calibration-rs's release, and drops the
workaround once a calibration-rs release fills it. Three are on calibration-rs's backlog
(DETECT-MARKER-BOARD, DETECT-PUZZLEPOLE, DETECT-TARGET-LAYOUT); the rest are not filed yet.

| Gap | What etendue does meanwhile |
|---|---|
| a marker-board detector config (DETECT-MARKER-BOARD) | calib-targets' marker-board detector on etendue's corner pass (`detect/marker.rs`) |
| a PuzzlePole detector config (DETECT-PUZZLEPOLE) | calib-targets' PuzzlePole detector on etendue's corner pass (`detect/pole.rs`) |
| a target-layout accessor: a target's points as calibration-rs lays them out (DETECT-TARGET-LAYOUT) | `etendue_synth::board` lays the target out from calib-targets' print |
| a ring-grid layout and codeword accessor | the ring grid's layout and codewords from ringgrid directly |
| the corner pass as public API | `detect/front/` rebuilds it, the Radon locator rule for rule; a test checks it against calibration-rs's on a rendered chessboard |
| `border_bits` in the ChArUco `TargetSpec` | a ChArUco board with a marker border other than 1 bit goes to calib-targets' ChArUco detector (`detect/charuco.rs`), set up as calibration-rs sets it up |

## What changes for users

- `--corners` takes `saddle_point`, `radon_locator`, `radon` and `chess`, for every kind.
  - `radon` on a ChArUco board, PuzzleBoard, marker board or PuzzlePole now means Radon alone.
    The old meaning ("ChESS located by Radon") is `radon_locator`.
- A PuzzleBoard defaults to the saddle point.
- `features.json`'s `detector` string names the corner setting, and calibration-rs's release and
  `[detector]` section where calibration-rs detects. A view's `reason` is calibration-rs's for its
  kinds.
