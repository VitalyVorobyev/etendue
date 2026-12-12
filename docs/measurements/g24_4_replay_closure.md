# G24.4: replay closure, a real cell rebuilt, lit and calibrated

- **Gate G24.4** (P24d), set before measuring: `etendue real replay` of a real calibration with
  no cover and a noise-free linear sensor recovers its truth (the real calibration): the
  replay's reprojection RMS (Euclidean, `√(Σ(du² + dv²)/n)`) **≤ 0.1 px**, its hand-eye
  **≤ 0.1 mm and ≤ 0.01°** from the truth's. The hand-eye distance the gate uses is the
  translation error of the calibrated transform: `gripper_se3_rig` eye-in-hand, `rig_se3_base`
  eye-to-hand. Eye-to-hand, that one carries the rotation error times the base-to-rig distance
  (its lever arm); the rig's position error in the base (`base_se3_rig`'s translation), free of
  it, is reported beside it and is not gated.
- **Result: PASS on `kuka_1` and the six-camera tilted rig; FAIL on the three-camera rig (both
  of its targets); not measurable on the coded six-camera dataset.**

  | Dataset | Views × cameras | Reprojection RMS | Hand-eye (gated) | Rig position, lever arm (not gated) | |
  |---|---|---|---|---|---|
  | `kuka_1` (public, eye-in-hand, chessboard) | 30 × 1 | 0.0977 px | 0.0871 mm, 0.0017° | 0.0871 mm (eye-in-hand: the same) | PASS |
  | six-camera tilted rig, plain ring grid (eye-to-hand) | 19 × 6 | 0.0192 px | 0.0530 mm, 0.0045° | 0.0264 mm, 0.39 m | PASS |
  | three-camera rig, large rings (eye-to-hand) | 8 × 3 | 0.0177 px | **0.293 mm**, 0.0081° | 0.242 mm, 0.42 m | FAIL |
  | three-camera rig, small rings (same cell, second target) | 8 × 3 | 0.0195 px | 0.0594 mm, **0.0181°** | 0.127 mm, 0.42 m | FAIL |
  | six-camera tilted rig, coded ring grid | — | — | — | — | not measurable |

  The three-camera rig fails on the hand-eye, not on the reprojection, and the lever-arm-free
  position does not change that (0.24 mm and 0.13 mm). The replay pipeline is exact on it: fed
  the true pixels of the same detected features, the same calibration recovers its truth to
  4e-7 mm (note 2, check A). The failure is the detector on the rendered images: off the true
  pixels by 0.086 px (large rings) and 0.044 px (small) RMS, against 0.024 px on the six-camera
  rig, and eight views do not average that out. Part of that error is the ring's projected
  inner edge's ellipse-centre offset, at slope 1; the rest is not perspective (note 2, check B).
  The coded six-camera dataset has no truth to replay. calibration-rs 1.1.0 does not converge on
  it: the reprojection RMS is about 4e20 px with `vcal run` (same manifest, configuration and
  device spec) as with `etendue real calibrate` (note 3).
- Measured: 2026-12-12, on etendue commit `df6d99b` (branch `p24d/real-replay`), calibration-rs
  1.1.0, Blender 5.2.2 (Cycles, Metal, Apple M4 Pro), 256 samples per pixel, a debug build
  (dependencies at `opt-level = 2`); the diagnostics of note 2 with `f4ef50c` (which only adds
  the rig's position to their output). The closure calibrations are bit-identical to those first
  measured on `33ff66d`, before the example cells' sensor was made generic (the camera-in-rig
  0.0905 mm of the large rings, printed 0.091 mm then, is 0.090 mm here).

## Procedure

```bash
etendue real calibrate kuka_1 -o runs/kuka_1                                  # public; vcal sample fetch kuka_1
etendue real replay runs/kuka_1 --cell examples/cell_closure.json -o replay/kuka_1
# the private rigs: ids, manifests and calibration-rs configuration changes in the git-ignored local/
etendue real calibrate <rig> --config <changes> -o runs/<rig>
etendue real replay runs/<rig> --cell examples/cell_closure.json -o replay/<rig>
# note 2's diagnostics, on a replay's output folder and the real run it replays
ETENDUE_REPLAY_OUT=replay/<rig> ETENDUE_REPLAY_RUN=runs/<rig> \
  cargo test -p etendue-cli --lib replay::diagnose -- --ignored --nocapture
#   ETENDUE_REPLAY_PIXELS=detector: the detector's pixels (the replay's own closure)
#   ETENDUE_REPLAY_NOISE_PX=<σ per axis> ETENDUE_REPLAY_SEEDS=<n>: true pixels plus noise
```

`replay_report.json`'s `closure` holds the check; its `calibration` holds `handeye`,
`handeye_position_mm` and `handeye_lever_m`. The cell, `examples/cell_closure.json`:
- **light:** an ambient white environment of 1 W/(m²·sr), table dark (power 0, placed at the
  rig), so no geometry is assumed about where a real table would stand;
- **target:** matte, white 0.8, black 0.04, no specular, no cover; the manifest's board where
  calibration-rs's target frame puts it;
- **sensor:** a generic 5 µm sensor, f/8, focused at the median target depth, noise off (each
  pixel its mean electrons, 8-bit), automatic exposure filling 95 % of the well.

The private manifests are calibration-rs's bench entries, the images and poses where they lie.
Their configuration changes are the bench's (eye-to-hand; pinhole, Brown–Conrady 5 with `k3`, `p1`,
`p2` fixed; a Scheimpflug sensor and a stated cover on the six-camera rig, which the replay
replaces with no cover). The real runs:

| Dataset | Real reprojection RMS | Points | Note |
|---|---|---|---|
| `kuka_1` | 0.152 px | 14 280 | |
| six-camera, plain | 0.119 px | 25 880 | calibration-rs's verdict: the final solve stopped on its iteration budget |
| three-camera, large rings | 0.098 px | 1 241 | |
| three-camera, small rings | 0.101 px | 2 945 | |

## Results

Errors of the replay's calibration against its truth (estimate − truth; the worst camera):

| | `kuka_1` | six-camera | three-camera, large | three-camera, small |
|---|---|---|---|---|
| reprojection RMS (per axis) | 0.0977 (0.0691) px | 0.0192 (0.0136) px | 0.0177 (0.0125) px | 0.0195 (0.0138) px |
| features detected / expected | 14 280 / 14 280 | 57 780 / 77 013 | 1 239 / 1 462 | 2 963 / 3 360 |
| detections against true pixels, RMS | 0.098 px | 0.024–0.025 px | 0.082–0.089 px | 0.042–0.046 px |
| `fx`, `fy` | 0.126 px | 0.145 px | 0.817 px | 0.418 px |
| `cx`, `cy` | 0.103 px | 0.261 px | 0.354 px | 0.218 px |
| `k1`, `k2` | 5.4e-4 | 2.2e-3 | 2.6e-3 | 2.3e-3 |
| tilt | — | 0.0043° | — | — |
| camera in the rig | — | 0.015°, 0.024 mm | 0.013°, 0.090 mm | 0.026°, 0.041 mm |
| hand-eye (gated) | 0.0017°, 0.087 mm | 0.0045°, 0.053 mm | 0.0081°, 0.293 mm | 0.0181°, 0.059 mm |
| rig position (not gated) | 0.087 mm | 0.026 mm | 0.242 mm | 0.127 mm |
| lever arm (base to rig) | — | 0.39 m | 0.42 m | 0.42 m |
| target pose | 0.0013°, 0.006 mm | 0.0003°, 0.003 mm | 0.0015°, 0.018 mm | 0.0009°, 0.009 mm |

Images: no pixel saturated. Paper 96–171 DN, ink 4.6–8.5 DN, Michelson contrast 0.90–0.91
(the paper is lit by the environment only, the exposure set by the brighter background).

## Characterisation: the six-camera rig over the light table (no gate)

The six-camera tilted rig (plain ring grid, its real run above) replayed in
`examples/cell_table.json`: the 125/350 mm light table at 2 W, `placement: auto`, the E-Ink
surface at 405 nm (white 0.20, black 0.025, a specular interface of n = 1.57 with a 15° lobe),
f/4, sensor noise on, 256 samples. Then the same under a 1.6 mm clear cover of n = 1.5
(`examples/cell_table_cover.json`), calibrated with the cover stated (`--cover-model stated`)
and ignored (`--cover-model none`). Measured on commit `df6d99b`.

**The station.** The rig's cameras sit on a circle a few centimetres across about their mean
axis, each tilted a little over 20° from it, inside the table's hole: they look up through it.
The target's centre is 0.11–0.16 m above the table, and no view's target reaches the table.

The images under the cover are rendered the same way for both cover models (the same seeds); the
GPU render is not bit-identical from run to run, so the two runs' detections differ by a few
features (55 448 and 55 446). Only the calibration differs, and it fails before the cover enters
it.

| | no cover | under the cover (stated or ignored) |
|---|---|---|
| exposure | 58–60 ms | 80–83 ms |
| paper / ink (DN), Michelson | 135–140 / 35–39, 0.57–0.59 | 100–107 / 27–32, 0.54–0.57 |
| features detected / expected | 57 770 / 77 013 | 55 446–55 448 / 76 427 |
| detections against true pixels | 0.025–0.026 px | 0.058–0.060 px; one camera 4.2 px |
| reprojection RMS | 0.021 px | — |
| hand-eye | 0.0044°, 0.050 mm (rig position 0.023 mm) | — |
| `fx`, `fy` / `cx`, `cy` (worst) | 0.14 / 0.26 px | — |
| calibration | converges | **fails**: Zhang's initialisation finds no camera that fits the 15 views left |

- **Without a cover** the table lights the E-Ink evenly enough. The specular interface lifts the
  ink to a quarter of the paper (Michelson 0.57, against 0.91 for the matte closure cell), yet the
  detector and the calibration do as well as in the closure (0.025 px; hand-eye 0.050 mm,
  0.0044°) with sensor noise on.
- **Under the clear cover** each view mirrors the table: a bright annulus, with the dark hole in
  it, lies over part of the target, and there the rings lose their contrast. Four of the 19
  views drop out of a camera's intrinsics initialisation, and Zhang's method fits no camera to
  the 15 left. One camera's detections include gross mismatches: 4.2 px RMS against the true
  pixels, the others 0.06 px, the truth including the refraction. The real images, taken with a
  stated cover but without this table, calibrated (0.12 px). So this is a prediction about the
  cell under a table, not a problem its own run had. The cover study (P24f) takes it up.

## Notes

1. **The replay is exact before rendering.** `real::replay::tests` builds the replay scene of a
   two-camera rig with distortion, a Scheimpflug tilt and `fx ≠ fy`, eye-in-hand and
   eye-to-hand, for a chessboard, a ChArUco board, a coded and a plain ring grid. Every
   ground-truth pixel is the calibration's own projection of calibration-rs's target point,
   within 1e-6 px; the target-frame mapping is exact to 1e-9 m. What a replay misses is
   therefore the render and the detector.
2. **The three-camera rig: why it fails.** Its rings are large on the sensor: outer diameter
   40 px (large rings) and 26 px (small) on average, against 18 px on the six-camera rig. The
   reprojection RMS (0.018 px) is far below the detections' error, so the error is systematic:
   the solve absorbs it into the focal lengths (all three up by 0.4–0.8 px) and the hand-eye.
   Not defocus: at f/64 the large rings give the same (0.083–0.090 px, hand-eye 0.32 mm,
   0.0095°; measured on `33ff66d`).

   **Check A: the pipeline is exact on this rig.** The replay calibrated exactly as `real
   replay` does it (calibration-rs's dataset runner, the run's configuration changes, the
   replay's detection cache), with each feature the detector found carrying its ground-truth
   pixel (the projection of the ring's centre) instead of the detector's: the same views, the
   same features, the same geometry. With the detector's own pixels the same harness gives the
   replay's closure to every digit.

   | | features | reprojection RMS | hand-eye | rig position | worst `fx`, `fy` |
   |---|---|---|---|---|---|
   | three-camera, large rings | 1 239 | 4.7e-8 px | 3.9e-7 mm, 2.6e-7° | 1.4e-7 mm | 4.7e-7 px |
   | three-camera, small rings | 2 963 | 7.0e-8 px | 2.1e-7 mm, 2.9e-8° | 9.6e-8 mm | 1.5e-6 px |
   | `kuka_1` (control) | 14 280 | 1.1e-8 px | 8.9e-8 mm, 9.4e-9° | 8.9e-8 mm | 8.1e-8 px |
   | six-camera (control) | 57 780 | 1.3e-7 px | 8.1e-8 mm, 3.8e-8° | 1.1e-7 mm | 8.6e-6 px |

   So the failure is entirely the detector on the rendered images: nothing in the scene, the
   render's geometry, the dataset or the calibration's observability loses accuracy.

   **And with noise but no bias?** The same true pixels plus Gaussian noise, eight seeds each,
   at σ = 0.0177 px per axis (0.025 px Euclidean, the detector's level on the six-camera rig) and
   σ = 0.03 px per axis (0.042 px Euclidean):

   | | σ per axis | hand-eye mm (gated), max | hand-eye °, max | over 0.01° | rig position, max | seeds passing the gate |
   |---|---|---|---|---|---|---|
   | large rings | 0.0177 px | 0.081 | 0.0098 | 0 of 8 | 0.069 mm | 8 of 8 |
   | large rings | 0.03 px | 0.134 | 0.0167 | 6 of 8 | 0.113 mm | 2 of 8 |
   | small rings | 0.0177 px | 0.072 | 0.0105 | 1 of 8 | 0.022 mm | 7 of 8 |
   | small rings | 0.03 px | 0.122 | 0.0178 | 2 of 8 | 0.038 mm | 6 of 8 |

   Eight views of three cameras meet 0.1 mm and 0.01° with unbiased noise at the six-camera
   rig's detection level, but only just (the worst angle 0.0098°, and one small-ring seed at
   0.0105°); at 0.03 px per axis they do not. The gate is marginal for this view count even
   without the bias.

   **Check B: how much of the detector's error is the ring's perspective.** For every detected
   ring, the ring's outer edge (`r₃`) and inner edge (`r₀`) are sampled at 360 points in the
   target plane, projected through the calibrated model (distortion included) at the view's
   pose, and fitted with a conic. Three predictions of the detection's offset from the true
   pixel: each ellipse's centre minus the projected centre, and the projective centre of the
   two conics (the image of their common centre, exact under a homography) minus it. Against
   the measured offsets (detection − true pixel), stacked over both axes:

   | | rings | measured RMS | prediction RMS | correlation | slope | RMS left after the prediction |
   |---|---|---|---|---|---|---|
   | large rings, inner-edge ellipse | 1 239 | 0.0864 px | 0.0436 px | 0.53 | 1.02 | 0.0742 px |
   | large rings, outer-edge ellipse | | | 0.183 px | 0.53 | 0.24 | 0.157 px (0.074 at its slope) |
   | small rings, inner-edge ellipse | 2 963 | 0.0437 px | 0.0195 px | 0.49 | 1.08 | 0.0383 px |
   | six-camera, inner-edge ellipse | 57 780 | 0.0242 px | 0.0072 px | 0.41 | 1.13 | 0.0228 px |

   The projective centre of the two conics is off the projected centre by under 5e-5 px RMS on
   all three (distortion is negligible across a ring), so a projective-centre estimator has no
   perspective bias to leave here. The detector's error does contain the inner edge's
   ellipse-centre offset, at slope 1.0–1.1 (against 0.24–0.28 for the outer edge's, which is the
   same direction four times longer), as if the inner edge's perspective offset survived the
   correction whole. That part is 26 % of the error's variance on the large
   rings, 23 % on the small, 11 % on the six-camera rig. What is left after it, 0.074, 0.038 and
   0.023 px RMS, is not perspective; it grows with the ring's size on the sensor (40, 26, 18 px)
   and this check does not identify it.

   **What calibration-rs does about it.** The replay detects as the bench configuration does,
   with `center_method = "photometric"` (`vision-calibration-detect` 1.1.0, ringgrid 0.19). That
   sets ringgrid's `circle_refinement` to `Photometric`, which first recovers the projective
   centre from the inner and outer conics (`ProjectiveCenter`, the correction for this bias) and
   then fits each marker photometrically through the board homography refined locally;
   calibration-rs keeps only the markers the fit refined. The correction is on; there is no
   further switch. Its alternative, `center_method = "ellipse"` (projective centre, no
   photometric fit), on the same large-ring images: detections 0.210 px RMS, replay reprojection
   0.176 px, hand-eye 0.096 mm and 0.138°: worse on every count.

   The gate is not relaxed; the replay reports what calibration-rs's detector does on this
   cell's images. With 8 views the hand-eye takes the bias whole.
3. **The coded six-camera dataset.** `etendue real calibrate` with the bench's configuration
   changes, with and without its device spec (`--device-spec`), and without the cover and blur
   shift: the solve diverges (observability check failed; reprojection RMS about 4e20 px). `vcal
   run` 1.1.0 diverges the same way. That is a calibration-rs finding on that dataset, for
   upstream; there is no truth to replay.
4. **`kuka_1`** passes by 2 % on the reprojection RMS: calibration-rs's chessboard detector
   finds the replay's corners 0.098 px RMS from their true pixels, as noisy as the reprojection
   RMS itself. The real run's is 0.152 px.
