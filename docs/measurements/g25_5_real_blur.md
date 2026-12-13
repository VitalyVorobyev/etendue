# G25.5: a real camera's blur, fitted from its calibration run, and its replay

- **G25.5** (P25b) asks whether a replay rendered with the blur that `etendue real blur` fits from a
  real run reproduces the real images' blur and detections. Thresholds (PLAN, owner-approved
  2026-12-12): per-camera median σ within ±5 %; per-feature σ RMS 0.15–0.2 px; the plane of best
  focus within 2° of the blur-fitted plane; per-camera detection count within ±10 %; per-view
  detection-map correlation ≥ 0.9. The noise law `var = a + b·σ²` (b within 30 %) is reported
  only. This record measures against them and changes nothing in the gate.
- **The detector ratio** is one number per camera, fitted from the real run (owner's decision,
  2026-12-13): no correction over σ or over the pattern. Its dependence on both is reported below
  as a limitation.
- **Datasets:**
  - the six-camera tilted rig (eye-in-hand, lenses tilted about 20°): its plain ring-grid dataset
    (19 views) and its coded ring-grid dataset (20 views), the same cameras;
  - the three-camera rig (8 views), in focus;
  - `kuka_1` (30 views, a chessboard detected with `detector.measure_blur`), in focus.

  The private rigs are given as aggregate and per-camera numbers only.
- Measured 2026-12-13 on branch `p25b/real-blur` (on `c4b4749`, calibration-rs 1.2.0). The fits and
  comparisons are at `121911e`. The renders were made at `4718b51` (plain, sharp, in-focus rigs) and
  `1ad7754` (coded; the same replay code with the cell's margin).
  Renders: Blender 5.2.2 (Cycles, Metal, Apple M4 Pro, a machine shared with other renders),
  adaptive sampling off, 256 samples, 4× supersampling when blurred.

## Summary

The six-camera rig, plain dataset, replayed with its fitted blur at the corrected robot poses:

| Criterion | Threshold | Measured | Verdict |
|---|---|---|---|
| Per-camera median σ | ±5 % | −1.0 to −4.7 % on cameras 0 and 2–5; −11.8 % on camera 1 | **FAIL** (camera 1) |
| Per-feature σ RMS | 0.15–0.2 px | 0.106–0.189 px (matched by view and board point) | PASS, read as at most 0.2 px |
| Plane of best focus | 2° from the blur-fitted plane | 0.0° (lens model against the free plane); the replay's free plane 0.0–0.1° from the real one on cameras 1–5 | PASS (see the note on what this tests) |
| Per-camera detection count | ±10 % | −2.7 % (camera 3), −10.7 % (camera 2), −25 % to −90 % (the rest) | **FAIL** |
| Per-view detection-map correlation | ≥ 0.9 | 0.26–0.88 | **FAIL** |
| Noise law, b within 30 % | report only | replay b 0.0009–0.0011 against real 0.0015–0.0031 | outside (35–70 % of the real b) |

The blur is reproduced; the detections are not. In the views the replay keeps, its blur matches
the real blur: per-feature σ RMS 0.11–0.19 px, mean −0.02 to −0.05 px, and the replay's free plane
0.0–0.1° from the real one. The detection deficit has one cause. The detector fails to anchor a plain
board by its origin dots in 58 of 114 replay images (18 of 114 real). In those images it finds 300–470
markers (0.03 px median from their true pixels in the image examined), so the marker detection
works. The anchoring
decision is marginal on this rig (see *Views that anchor no grid*). It is calibration-rs's ring-grid
detector, not etendue's geometry or blur.

Because of the lost views, the replay's own calibration fails ("camera 0 has insufficient views").
The comparison therefore reads the replay against its own truth, which needs no replay calibration.

The coded dataset of the same rig is anchored by its codes, not by dots. Its blurred replay (cell
`blur.margin_px` 64) keeps every view and calibrates (reprojection RMS 0.027 px; hand-eye 0.018°,
0.081 mm against the truth):

| Criterion | Threshold | Measured | Verdict |
|---|---|---|---|
| Per-camera median σ | ±5 % | −2.1 to +3.7 % | PASS |
| Per-feature σ RMS | 0.15–0.2 px | 0.208–0.271 px | **FAIL** |
| Plane of best focus | 2° | 0.0° (lens model against the free plane); the replay's free plane 0.1° from the real one | PASS |
| Per-camera detection count | ±10 % | −1.0 to −4.9 % | PASS |
| Per-view detection-map correlation | ≥ 0.9 | 0.83–0.86 (per-view counts 0.97–0.99) | **FAIL** |
| Noise law, b within 30 % | report only | within on 5 of 6 cameras (−22 to +23 %), +40 % on camera 5 | report |

G25.5 therefore fails on both datasets, on different criteria. On the plain dataset, the detector's
dot anchoring loses views. On the coded dataset, the per-feature scatter of σ is above 0.2 px. The
real coded fit leaves 0.21–0.27 px RMS, and the detector's own scatter on the replay's images
(rendered with the model's blur exactly) is 0.085–0.094 px, so the real scatter dominates. The map
correlation also falls short: the replay finds the same number of points per view but not all the
same points.

The detector ratio is not the same for the two patterns: the coded dataset's k is 0.04–0.19 higher
per camera, 5.8–20 standard errors apart. One shared k per camera costs 4–11 % in RMS.

The in-focus rigs test the floor only:
- three-camera rig: median σ +5.1 to +6.2 %, counts +0.8 to +1.3 %, map correlation 0.82–0.91;
- `kuka_1`: +2.5 %, the same 14 280 detections.

Open questions:
- **(a) The 14 px twin offset** is calibration-rs's per-view robot-pose refinement. With the
  corrected poses a detection lies 1.5–1.8 px from its projection, against 12.8–15.4 px with the
  recorded ones. `real replay --robot-poses corrected` uses them.
- **(b) The views that anchor no grid** are the dot anchoring of a plain board, not the poses. At
  the corrected poses the sharp replay still loses 8 views on each of cameras 1 and 4, the same 8.
- **(c) `placement: auto` for an eye-in-hand rig:** the table goes under the target at the rig's
  station. The cameras look through its hole, and no view looks through the table.

## Procedure

```bash
# the real runs, calibration-rs 1.2.0 (ids and configuration in the git-ignored local/)
etendue real calibrate <rig> --config <changes> [--device-spec <spec>] -o runs/<rig>
etendue real calibrate <kuka_1 manifest with detector.measure_blur = true> -o runs/kuka_1_blur
# the fit: the bare cell (examples/cell_table.json at the rig's 6.9 µm, 720×540 sensor; kuka_1
# the closure cell), f/4 stated (kuka_1 f/8)
etendue real blur runs/<rig> --cell <bare cell> -o blur/<rig>
etendue real blur runs/<rig> --cell <bare cell> --fixed-tilt -o blur/<rig>_fixed   # the calibrated tilt's direction
# the replays: the fitted cell (the coded one with blur.margin_px = 64), the corrected robot poses
etendue real replay runs/<rig> --cell blur/<rig>/cell.json --robot-poses corrected -o replay/<rig>_blur
etendue real replay runs/<rig> --cell <bare cell> --robot-poses corrected -o replay/<rig>_sharp
# the comparison, read against each replay's truth (written into a replay's report too)
etendue real blur runs/<rig> --cell <bare cell> -o cmp/<rig> --replay replay/<rig>_blur
# one ratio per camera across the two patterns (test-only harness, prints)
ETENDUE_BLUR_RUNS=runs/<plain>,runs/<coded> ETENDUE_BLUR_CELL=<bare cell> \
  ETENDUE_BLUR_REPLAYS=replay/<plain>_blur,replay/<coded>_blur \
  cargo test --release -p etendue-cli pattern_dependence -- --ignored --nocapture
```

## The fit

The fit uses every feature's `PointBlur` (σ = √(tr Σ/2), the pixel included) and the calibration's
geometry, with the views at the corrected robot poses. Per camera it fits:
- the pupil magnification `m_p`;
- the focus distance from the image plane;
- the azimuth of the physical sensor tilt about the axis, beyond the calibrated tilt's direction;
- the detector ratio `k` at f/4;
- the floor σ.

The loss is soft-L1 with a 0.2 px scale; the uncertainties are Gauss–Newton standard errors. A fit
takes 4 s per run (release build).

### Six-camera rig, plain (σ 0.66–2.5 px)

| Camera | Features | σ median (px) | m_p | Focus (mm) | k at f/4 | Floor (px) | Azimuth (°) | RMS (px) | Explained | At the calibrated tilt: RMS, explained | Renders f/ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 3558 | 1.125 | 2.246 ± 0.007 | 140.3 ± 0.1 | 1.410 ± 0.005 | 0.618 ± 0.003 | 5.47 ± 0.04 | 0.120 | 0.94 | 0.254, 0.73 | 3.23 |
| cam1 | 4305 | 1.210 | 2.402 ± 0.008 | 140.2 ± 0.1 | 1.421 ± 0.006 | 0.600 ± 0.005 | −3.48 ± 0.04 | 0.171 | 0.90 | 0.232, 0.81 | 3.20 |
| cam2 | 4867 | 1.230 | 2.526 ± 0.006 | 142.4 ± 0.1 | 1.415 ± 0.004 | 0.619 ± 0.004 | 8.26 ± 0.04 | 0.138 | 0.94 | 0.372, 0.58 | 3.22 |
| cam3 | 5274 | 1.248 | 2.146 ± 0.005 | 137.9 ± 0.1 | 1.417 ± 0.004 | 0.665 ± 0.004 | 3.55 ± 0.04 | 0.160 | 0.92 | 0.217, 0.85 | 3.21 |
| cam4 | 4545 | 1.181 | 2.747 ± 0.012 | 137.4 ± 0.1 | 1.255 ± 0.006 | 0.714 ± 0.005 | −3.36 ± 0.06 | 0.203 | 0.85 | 0.248, 0.78 | 3.63 |
| cam5 | 3722 | 1.146 | 2.610 ± 0.016 | 136.1 ± 0.2 | 1.273 ± 0.009 | 0.672 ± 0.006 | −13.74 ± 0.07 | 0.209 | 0.82 | 0.428, 0.27 | 3.58 |

- **Halves:** the even and the odd views agree to 0.04 in k and 0.3° in azimuth.
- **The tilt azimuth:** the calibrated tilt's direction leaves 0.22–0.43 px RMS, and turning it by
  3–14° brings that to 0.12–0.21 px. Where the turn comes from is not settled (see the book's blur
  page). With `--fixed-tilt`, the free plane lies 3.3–13.3° from the lens model's plane, and camera
  5 fits k 0.68 at 0.43 px RMS.
- **The planes of best focus** lie 72.5–74.7° from fronto-parallel. With the azimuth fitted, the
  lens model's plane and the free plane agree to 0.002°. This agreement is by construction: the lens
  model with a free azimuth spans the same three-parameter family of planes as the free fit. So the
  2° criterion checks little on the real side. It is informative between runs: the replay's free
  plane against the real one.
- **The robot-pose corrections:** median 0.31° and 1.77 mm, largest 0.67° and 3.91 mm. The export's
  per-view poses equal the corrected chain to 8e-16°.

**One k per camera across σ** (the residual σ_model − σ_measured in bands of the model's σ, each
camera's own fit):

| Camera | k a band alone needs, in bands σ < 1 / 1–1.5 / 1.5–2 / 2–2.5 / 2.5–3 px | Mean residual per band (px) |
|---|---|---|
| cam0 | 1.34 / 1.38 / 1.43 / 1.42 / 1.43 | −0.005 … +0.020 |
| cam1 | 1.37 / 1.47 / 1.42 / 1.40 / 1.41 | −0.026 … +0.048 |
| cam2 | 1.37 / 1.41 / 1.43 / 1.41 / 1.43 | −0.005 … +0.023 |
| cam3 | 1.38 / 1.42 / 1.43 / 1.42 / 1.41 | −0.011 … +0.031 |
| cam4 | 1.21 / 1.23 / 1.26 / 1.29 / 1.24 | −0.017 … +0.075 |
| cam5 | 1.21 / 1.26 / 1.29 / 1.27 / 1.31 | −0.041 … +0.008 |

Over the plain run's σ range one k holds per camera within its band residuals of ±0.05 px (±0.08 px
on camera 4). The band below 1 px needs a k about 4 % lower; there the floor dominates and k is
weakly determined.

### Six-camera rig, coded (σ 0.7–6 px)

| Camera | Features | σ median (px) | m_p | Focus (mm) | k at f/4 | Floor (px) | Azimuth (°) | RMS (px) | Explained | At the calibrated tilt: RMS, explained | Renders f/ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 2609 | 1.956 | 2.195 ± 0.009 | 142.8 ± 0.1 | 1.500 ± 0.006 | 0.679 ± 0.008 | 5.2 ± 0.1 | 0.211 | 0.97 | 0.342, 0.91 | 3.06 |
| cam1 | 2554 | 2.052 | 2.393 ± 0.012 | 142.6 ± 0.1 | 1.475 ± 0.007 | 0.622 ± 0.012 | −3.3 ± 0.1 | 0.268 | 0.95 | 0.319, 0.93 | 3.11 |
| cam2 | 2508 | 2.023 | 2.483 ± 0.009 | 143.8 ± 0.1 | 1.480 ± 0.005 | 0.640 ± 0.009 | 7.9 ± 0.1 | 0.218 | 0.97 | 0.480, 0.85 | 3.10 |
| cam3 | 2526 | 1.920 | 2.130 ± 0.009 | 139.0 ± 0.1 | 1.460 ± 0.006 | 0.667 ± 0.008 | 3.7 ± 0.1 | 0.216 | 0.96 | 0.282, 0.94 | 3.14 |
| cam4 | 2403 | 1.908 | 2.647 ± 0.011 | 138.0 ± 0.1 | 1.436 ± 0.006 | 0.710 ± 0.008 | −2.8 ± 0.1 | 0.259 | 0.95 | 0.300, 0.93 | 3.20 |
| cam5 | 2354 | 1.928 | 2.437 ± 0.012 | 137.5 ± 0.1 | 1.458 ± 0.007 | 0.707 ± 0.010 | −12.8 ± 0.1 | 0.273 | 0.95 | 0.685, 0.66 | 3.15 |

- **Shared with the plain fit:** the same cameras give the same azimuths within 0.6° (1.0° on camera
  5), focus within 2 mm and m_p within 0.1 (0.17 on camera 5).
- **The bands:** every camera needs k 1.35–1.50 between 1 and 4 px. Above 4 px the model
  over-predicts by 0.13–0.30 px, and the band below 1 px needs k 1.54–1.77.

### One k per camera across the two patterns

Each dataset is fitted on its own and then both jointly: one set of optics, one k and one floor per
camera over both datasets' features.

| Camera | k plain | k coded | Difference | Joint k | RMS plain: alone, joint | RMS coded: alone, joint |
|---|---|---|---|---|---|---|
| cam0 | 1.410 ± 0.005 | 1.500 ± 0.006 | +0.090 (12.0 σ) | 1.487 ± 0.003 | 0.120, 0.132 | 0.211, 0.226 |
| cam1 | 1.421 ± 0.006 | 1.475 ± 0.007 | +0.054 (5.8 σ) | 1.456 ± 0.004 | 0.171, 0.180 | 0.268, 0.283 |
| cam2 | 1.415 ± 0.004 | 1.480 ± 0.005 | +0.065 (9.7 σ) | 1.451 ± 0.003 | 0.138, 0.143 | 0.218, 0.229 |
| cam3 | 1.417 ± 0.004 | 1.460 ± 0.006 | +0.043 (6.2 σ) | 1.441 ± 0.003 | 0.160, 0.165 | 0.216, 0.227 |
| cam4 | 1.255 ± 0.006 | 1.436 ± 0.006 | +0.180 (20.2 σ) | 1.386 ± 0.004 | 0.203, 0.225 | 0.259, 0.274 |
| cam5 | 1.273 ± 0.009 | 1.458 ± 0.007 | +0.185 (16.2 σ) | 1.415 ± 0.006 | 0.209, 0.221 | 0.273, 0.289 |

**k is not the same within its uncertainty across the two patterns.** The difference is positive on
every camera, 3–15 % of k. The joint fit costs 3–11 % in RMS on each dataset. Under the joint k:
- the plain dataset's residual rises with σ: +0.06 to +0.18 px at 2–3 px on cameras 4 and 5,
  +0.06 to +0.10 px on the others;
- the coded dataset's residual falls: −0.24 to −0.42 px above 4 px.

**Which side it belongs to.** The coded board's markers are larger and carry a code band, and its
features reach σ ≈ 6 px. G25.3 measured, on synthetic images whose blur is exactly known, that the
detector's k rises over σ from 1.05 to 1.37 on a coded ring grid (to 1.12 on a chessboard). So a k
that grows with σ and with the coded pattern is at least partly the detector's blur estimator
(calibration-rs), not the optics model.

On real data the replays separate the two as far as they go:
- **The plain replay** renders the fitted model exactly. Its own fit holds one k per camera at
  0.032–0.041 px RMS, with band residuals within ±0.04 px up to 2.5 px and −0.06 to −0.08 px at
  2.5–3 px. Over the plain run's σ range the detector's own trend on the model's images is that
  small.
- **The real plain run's** band residuals are of the same size. Its σ range does not separate the
  two sides.
- **The coded replay** renders the coded fit exactly. Its own fit, with one k per camera, leaves the
  detector's trend over σ: −0.05 px below 1 px, +0.05 to +0.09 px at 1–2 px, −0.02 to −0.09 px above
  3 px, at 0.085–0.094 px RMS. The real coded run's band residuals have the same shape at 1–4 px. The
  real run over-predicts by 0.13–0.30 px above 4 px, against 0.04–0.09 px for the detector on the
  model's images. Above 4 px, then, most of the real excess is not the detector: it is the optics
  model or the real PSF's shape at large defocus.
- **The pattern dependence on known blur:** on the replays' own images, the detector's ratio is
  1.106–1.122 on the plain board and 1.211–1.221 on the coded board. That is a coded / plain ratio
  of 1.09–1.10 from the detector alone, over each run's σ range.
  - Real: 1.03–1.06 on cameras 0–3, 1.14 on cameras 4 and 5.
  - So the detector accounts for a pattern difference of the real size. Cameras 4 and 5, whose plain
    k is 0.15 lower than the others', are not explained.
- **Where the limitation lies:** the pattern dependence of k is mostly the detector's blur estimator
  (calibration-rs), as G25.3 found on synthetic images. The over-prediction above 4 px is mostly on
  the optics side. G25.3 stays FAIL and open.

### The in-focus rigs: the floor only

- **The three-camera rig** (σ 0.48–0.82 px): the defocus is not determined (explained 0.01–0.09, no
  standard errors). The cell gets the floor alone: 0.48, 0.45, 0.56 px. The detections lie 0.06–0.09
  px from their projections with the corrected robot poses, 0.36–0.38 px with the recorded ones.
- **`kuka_1`** (14 035 features, σ median 0.70 px): not determined (explained 0.31, standard errors
  out of bounds). The floor is 0.53 px. The corrections are 0.06° and 0.62 mm median. The geometry
  check is 0.13 px with the corrected poses, 1.98 px with the recorded ones.

## The replays against the real runs

All replays are at the corrected robot poses. σ is per camera, real / replay. The residual RMS is
the real calibration's reprojection residual against the replay's detection error against its
truth.

### Six-camera rig, plain, blurred

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r | Per-view r | Views lost | Free planes apart (°) | k at f/4 | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.125 / 1.096 | −2.6 % | 328 | 0.106 | −0.019 | 3558 / 351 | −90.1 % | 0.255 | 0.237 | 11 | — (one view) | 1.410 / — | — | 0.133 / 0.035 |
| cam1 | 1.210 / 1.067 | −11.8 % | 1470 | 0.154 | −0.040 | 4305 / 1593 | −63.0 % | 0.485 | 0.494 | 11 | 0.1 | 1.421 / 1.383 | 1.108 | 0.105 / 0.036 |
| cam2 | 1.230 / 1.172 | −4.7 % | 4075 | 0.130 | −0.035 | 4867 / 4346 | −10.7 % | 0.835 | 0.800 | 3 | 0.0 | 1.415 / 1.390 | 1.118 | 0.125 / 0.047 |
| cam3 | 1.248 / 1.192 | −4.4 % | 4794 | 0.155 | −0.048 | 5274 / 5134 | −2.7 % | 0.880 | 0.833 | 1 | 0.0 | 1.417 / 1.396 | 1.122 | 0.125 / 0.044 |
| cam4 | 1.181 / 1.168 | −1.0 % | 3003 | 0.177 | −0.028 | 4545 / 3401 | −25.2 % | 0.686 | 0.690 | 6 | 0.0 | 1.255 / 1.230 | 1.115 | 0.115 / 0.039 |
| cam5 | 1.146 / 1.107 | −3.5 % | 1497 | 0.189 | −0.025 | 3722 / 1710 | −54.1 % | 0.519 | 0.506 | 8 | 0.0 | 1.273 / 1.237 | 1.106 | 0.113 / 0.034 |

- **The replay's detector ratio on its own renders** is 1.106–1.122. This is its fitted k at f/4
  times its rendering f-number over 4, against the 1.138 the cell assumed (G25.3, untilted). The
  replay's σ lands 1–5 % under the real one in the matched features (mean −0.02 to −0.05 px),
  consistent with that.
- **Camera 1's median** is 11.8 % low, but the replay keeps only 5 of its 16 real views, so the two
  medians are over different views. On the features found in both, the mean difference is
  −0.040 px.
- **The noise law** (ten σ² bins, the variance from the median |r|²):
  - real: a 0.0001–0.0023 px², b 0.0015–0.0031;
  - replay: a −0.0008 to −0.0005 px², b 0.0009–0.0011.

  The real residuals include the calibration's model error, and the replay's are detection errors
  against truth, so the two b are not the same quantity. The replay's b is 35–70 % of the real b.

### Blur on against blur off (six-camera rig, plain)

The sharp replay renders with no blur and finds far more than the real images show: 13 325, 5 121,
12 795, 12 998, 5 533 and 12 661 features, against 3 558–5 274 real (+19 % to +275 %). Its σ is
0.56 px against 1.15–1.25 real (−50 to −55 %), and its map correlation is 0.11–0.23. Its detection
error against truth is 0.027–0.030 px; blurred it is 0.034–0.047 px on the features each finds.
Blurring brings the counts of cameras 2 and 3 to within −11 % and −3 % of the real counts, and their
map correlation from 0.22 to 0.84–0.88.

### Views that anchor no grid (question b)

| Camera | Views the real run anchors (of 19) | Blurred replay | Sharp replay |
|---|---|---|---|
| cam0 | 12 | 1 | 19 |
| cam1 | 16 | 5 | 11 |
| cam2 | 19 | 16 | 19 |
| cam3 | 19 | 18 | 19 |
| cam4 | 17 | 11 | 11 |
| cam5 | 13 | 5 | 19 |

- **The markers are found.** In every replay image that anchors no grid, the detector finds
  markers: 300–470 blurred, 770–1 015 sharp. In the blurred lost image examined (camera 0, view 2)
  their centres lie 0.03 px (median) from the true pixels, so the image and the geometry are right. The detector rejects every
  marker as unanchored: it did not read the origin dots.
- **The sharp replay** loses the same eight views (2, 11, 13–18) on cameras 1 and 4, which face each
  other across the rig. The blurred replay anchors four of them on each camera.
- **The decision is marginal.** Each of 11 lost or kept blurred images was perturbed four ways:
  - 2 DN of Gaussian noise;
  - gain 0.6;
  - a contrast stretch;
  - a mild unsharp mask.

  Of the 44 perturbed images, 2 noisy lost images anchored and 1 sharpened kept image was lost; the
  others kept their outcome.
- **The dots are where the real board has them.** The replay draws them from ringgrid's layout,
  where the real images show them.

So the anchoring of a plain ring grid by its dot triad sits near its evidence threshold on this
rig, on real and replayed images alike. It is a property of calibration-rs's ring-grid detector
(ringgrid's dot anchoring), to report upstream. Nothing in etendue's replay changes it. The coded
board, anchored by its codes, avoids it.

### Six-camera rig, coded, blurred

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r | Per-view r | Views lost | Free planes apart (°) | k at f/4 | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.956 / 1.919 | −1.9 % | 2379 | 0.208 | +0.050 | 2609 / 2481 | −4.9 % | 0.842 | 0.986 | 0 | 0.1 | 1.500 / 1.595 | 1.220 | 0.173 / 0.103 |
| cam1 | 2.052 / 2.019 | −1.6 % | 2364 | 0.271 | +0.055 | 2554 / 2514 | −1.6 % | 0.830 | 0.988 | 0 | 0.1 | 1.475 / 1.569 | 1.221 | 0.176 / 0.119 |
| cam2 | 2.023 / 2.064 | +2.0 % | 2330 | 0.219 | +0.049 | 2508 / 2477 | −1.2 % | 0.833 | 0.984 | 0 | 0.1 | 1.480 / 1.565 | 1.213 | 0.192 / 0.117 |
| cam3 | 1.920 / 1.932 | +0.6 % | 2366 | 0.212 | +0.058 | 2526 / 2502 | −1.0 % | 0.854 | 0.977 | 0 | 0.1 | 1.460 / 1.549 | 1.217 | 0.170 / 0.102 |
| cam4 | 1.908 / 1.978 | +3.7 % | 2228 | 0.235 | +0.052 | 2403 / 2368 | −1.5 % | 0.851 | 0.979 | 0 | 0.1 | 1.436 / 1.515 | 1.211 | 0.152 / 0.113 |
| cam5 | 1.928 / 1.888 | −2.1 % | 2190 | 0.261 | +0.037 | 2354 / 2314 | −1.7 % | 0.855 | 0.972 | 0 | 0.1 | 1.458 / 1.547 | 1.217 | 0.142 / 0.107 |

- **The ratio on the replay's images:** 1.211–1.221, against the 1.147 the cell assumed (G25.3,
  untilted). The replay's matched σ is 0.04–0.06 px above the real σ, while the medians agree within
  ±4 %.
- **Contrast and detection error:** the replay's Michelson contrast is 0.35–0.37, and its detection
  error against truth is 0.10–0.12 px (σ up to 6 px).
- **The noise law** (b): real 0.0009–0.0018, replay 0.0011–0.0014.

### The in-focus rigs

| Rig, camera | σ median (px) | Change | Per-feature RMS (px) | Detected | Change | Map r | Per-view r |
|---|---|---|---|---|---|---|---|
| three-camera, cam0 | 0.557 / 0.588 | +5.5 % | 0.074 | 453 / 457 | +0.9 % | 0.867 | 0.998 |
| three-camera, cam1 | 0.537 / 0.565 | +5.1 % | 0.072 | 389 / 394 | +1.3 % | 0.817 | 0.995 |
| three-camera, cam2 | 0.625 / 0.664 | +6.2 % | 0.081 | 399 / 402 | +0.8 % | 0.905 | 0.989 |
| `kuka_1` | 0.702 / 0.720 | +2.5 % | 0.079 | 14 280 / 14 280 | 0.0 % | — (every point found in both) | — |

The floor-only cells reproduce the counts. The three-camera rig's σ lands 5–6 % high. The sharp
replay shows that the detector's own minimum on a rendered image is about 0.56 px (σ 0.562–0.567 px
with no blur). That is the same size as this rig's measured σ (0.54–0.63 px), so a floor added in
quadrature to the model overshoots. The free planes and ratios of these rigs are not determined
and mean nothing.

## Notes

1. **Prior art.** These fits reproduce the P25 blur study's (a separate worktree, now superseded):
   the per-camera azimuth turn, k ≈ 1.4 at f/4 and the floor ≈ 0.6–0.7 px on the six-camera rig.
2. **A coded replay refused after rendering.** The first blurred replay of the coded dataset rendered
   for 1 h 47 min and was then refused: its blur reached 34 px past the 32 px margin. The replay
   cell had no way to raise the margin. A cell's `blur.margin_px` now does, and a flat target's
   blur is checked before Blender runs. The 34 px came from the depth pass beyond the target, which
   only the render gives, so that check would not have caught this case.
3. **Gate wording.** "Per-feature RMS 0.15–0.2 px" is read as at most 0.2 px. Every camera is at
   or under it; four of six are under 0.15 px.
