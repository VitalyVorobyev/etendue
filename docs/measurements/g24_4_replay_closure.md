# G24.4: replay closure, a real cell rebuilt, lit and calibrated

- **Gate G24.4** (P24d), set before measuring: `etendue real replay` of a real calibration with
  no cover and a noise-free linear sensor recovers its truth (the real calibration): the
  replay's reprojection RMS (Euclidean, `√(Σ(du² + dv²)/n)`) **≤ 0.1 px**, its hand-eye
  **≤ 0.1 mm and ≤ 0.01°** from the truth's. The hand-eye distance the gate uses is the
  translation error of the calibrated transform: `gripper_se3_rig` eye-in-hand, `rig_se3_base`
  eye-to-hand. Eye-to-hand, that one carries the rotation error times the base-to-rig distance
  (its lever arm); the rig's position error in the base (`base_se3_rig`'s translation), free of
  it, is reported beside it and is not gated.
- **Gate G24.4, revised on 2026-12-12 by the owner's decision, after the measurements below;
  the original gate and its verdicts are kept in the record.** Closure is judged against the
  pose set's own predicted uncertainty, with a separate absolute check:
  1. **Exactness (absolute):** the replay calibrated from its own true pixels (the same views
     and features, note 2) recovers the truth: reprojection RMS ≤ 1e-3 px, hand-eye ≤ 1e-3 mm
     and ≤ 1e-4°.
  2. **Closure with the detector:** reprojection RMS ≤ 0.1 px, and the hand-eye error (the gated
     translation and angle) ≤ max(0.1 mm, 3σ_t) and ≤ max(0.01°, 3σ_r). σ_t and σ_r are the pose
     set's noise-driven hand-eye errors: the RMS over 16 seeds of the calibration from true
     pixels plus Gaussian noise at the replay's random detection error, its repeatability: the
     per-axis RMS of the difference between the detections of two renders of the same views
     with different render seeds, /√2, pooled over the cameras.
  3. The systematic part of the detection error (its total RMS against the repeatability) is
     the detector's bias: it has no allowance beyond the absolute floor, and what exceeds (ii)
     is reported as bias with its cause.

  The revision was first written with σ at the replay's total detection error, and corrected the
  same day: with that, a detector's bias would set its own tolerance (both three-camera rows
  passed on it).
- **Gate G24.4, criterion (ii)'s rotation restated on 2026-12-13 by the owner's decision, after
  the measurements (the 1.2.0 section below); the revised gate above and its verdicts are kept.**
  In (ii) the hand-eye **rotation** is judged on the principal-point-invariant rotation error: the
  hand-eye rotation error once the turn that the reference camera's principal-point error implies
  is removed, against the same limit max(0.01°, 3σ_r). A principal-point error δc of the reference
  camera (whose frame is the rig's) is absorbed by a turn of the rig of (δcy/fy, −δcx/fx) about its
  x and y axes, which the hand-eye takes. The rotation as calibrated stays in the report, not gated.
  Everything else is unchanged, the translation criterion included (eye-to-hand the translation of
  `rig_se3_base`, which carries rotation × lever arm); the translation with the same turn removed
  is reported beside it, not gated, with the lever-arm-free rig position. The reference camera is
  the one whose `cam_se3_rig` in the truth is the identity (calibration-rs's rig frame; a single
  camera is its own). `replay_report.json`'s closure judges it so (`handeye_invariant_deg`).
- **Gate G24.4, criterion (ii)'s translation restated on 2026-12-13 by the owner's decision,
  after the rotation's restatement and its numbers; the wordings above and their verdicts are
  kept.** In (ii) the hand-eye **translation** is judged, like the rotation, with the reference
  camera's principal-point turn removed: the translation error of the hand-eye once that turn is
  composed back onto the estimate, against the same limit max(0.1 mm, 3σ_t). The translation as
  calibrated (eye-to-hand `rig_se3_base`'s, carrying rotation × lever arm) and the lever-arm-free
  rig position stay in the report, not gated. `replay_report.json`'s closure judges
  `handeye_invariant_mm` and `handeye_invariant_deg` (the raw `handeye_mm`, `handeye_deg` only
  when the rig has no reference camera).
- **Result (gate as restated twice): (i) PASS on all (unchanged). (ii) PASS on `kuka_1`, the
  six-camera tilted rig's coded dataset (off and on) and the three-camera rig's two targets with
  the distortion-aware pass on; FAIL on both three-camera targets with the option off, on the
  translation:** large rings 0.263 mm, small rings 0.135 mm with the turn removed, against
  0.1 mm. **The small rings off passed under the previous wording** (0.059 mm as calibrated) and
  fail now; the large rings on failed (0.123 mm as calibrated) and pass now (0.029 mm). Every
  invariant rotation passes (0.0015–0.0031°). Re-judged from the kept calibrations, nothing
  re-rendered; the table is in the section "2026-12-13: the translation criterion restated". Not
  re-evaluated: the six-camera rig's plain ring grid and the 1.1.0 rows, as below.
- **Result (rotation restated, translation as calibrated; history): (i) PASS on all (unchanged). (ii) PASS on `kuka_1` (re-run on 1.2.0),
  the six-camera tilted rig's coded dataset (off and on) and the three-camera rig's small rings
  (off and on); FAIL on the three-camera rig's large rings, off and on, on the translation**
  (0.292 and 0.123 mm against 0.1 mm; their invariant rotations 0.0031° and 0.0029° pass). Not
  re-evaluated under the restated criterion: the six-camera rig's plain ring grid (no kept
  output, its manifest not on the measuring machine) and the 1.1.0 rows (no kept results; 1.2.0
  off reproduces them). The table is in the section "2026-12-13: the rotation criterion restated".
- **Result (revised gate): (i) PASS on all five datasets. (ii) PASS on `kuka_1` and the
  six-camera rig (both its targets); FAIL on both three-camera targets, on detector bias:** their ring centres are pulled towards
  the principal point by the lens's distortion across a large ring (note 2), about 13 (large rings)
  and 7.5 (small) times the detections' random error.

  | Dataset | (i) from true pixels: reprojection; hand-eye | detection error per axis: random σ / total | σ_t, σ_r | hand-eye error | error / σ (t, r) | (ii) |
  |---|---|---|---|---|---|---|
  | `kuka_1` | 1.1e-8 px; 8.9e-8 mm, 9.4e-9° | 0.0100 / 0.0692 px | 0.0151 mm, 0.00056° | 0.0871 mm, 0.0017° | 5.8, 3.0 | PASS (on the floor) |
  | six-camera tilted rig (eye-in-hand) | 5.0e-7 px; 7.8e-7 mm, 2.4e-7° | 0.0053 / 0.0183 px | 0.0004 mm, 0.00035° | 0.0236 mm, 0.0043° | 59, 12 | PASS (on the floor) |
  | six-camera tilted rig, coded ring grid (eye-in-hand) | 9.3e-7 px; 4.4e-7 mm, 1.7e-7° | 0.0044 / 0.0429 px | 0.0004 mm, 0.00062° | 0.0660 mm, 0.0037° | 165, 6.0 | PASS (on the floor) |
  | three-camera rig, large rings | 4.7e-8 px; 3.9e-7 mm, 2.6e-7° | 0.0048 / 0.0611 px | 0.0109 mm, 0.00213° | **0.293 mm**, 0.0081° | 27, 3.8 | **FAIL** (bias) |
  | three-camera rig, small rings | 7.0e-8 px; 2.1e-7 mm, 2.9e-8° | 0.0041 / 0.0309 px | 0.0071 mm, 0.00145° | 0.0594 mm, **0.0181°** | 8.4, 12 | **FAIL** (bias) |

  The repeatability is of the closure cell's renders (256 samples per pixel, sensor noise off),
  over the features both renders found (14 280, 62 302, 20 859, 1 224 and 2 933). The second renders
  are the same render jobs at Cycles seed 1, each camera at the replay's exposure. Every seed
  calibrated, and every replay's reprojection RMS is under 0.1 px. On every dataset the detection
  error is mostly bias, and on the two that pass the bias's hand-eye error lies under the
  absolute floor though many σ out.

  Context only, not the gate: σ_t and σ_r of each pose set at a reference noise per axis, how
  much the absolute floor allows for that pose set at realistic detector noise; and, as an
  upper bound, at the replay's whole detection error as if all of it were noise (the first
  wording of the revision).

  | Pose set | at 0.018 px | at 0.03 px | at the whole detection error |
  |---|---|---|---|
  | `kuka_1` (30 × 1) | 0.0240 mm, 0.00087° | 0.0340 mm, 0.00121° | 0.0622 mm, 0.00219° (0.0692 px) |
  | six-camera (19 × 6) | 0.0011 mm, 0.00117° | 0.0013 mm, 0.00190° | 0.0011 mm, 0.00119° (0.0183 px) |
  | six-camera, coded (20 × 6) | 0.0014 mm, 0.00254° | 0.0022 mm, 0.00420° | 0.0030 mm, 0.00600° (0.0429 px) |
  | three-camera, large rings (8 × 3) | 0.0401 mm, 0.00796° | 0.0662 mm, 0.01327° | 0.134 mm, 0.0270° (0.0611 px) |
  | three-camera, small rings (8 × 3) | 0.0307 mm, 0.00635° | 0.0508 mm, 0.01055° | 0.0522 mm, 0.0109° (0.0309 px) |

  At 0.03 px per axis the three-camera rig's 3σ_r is over 0.03°: its eight views can meet the
  absolute 0.01° only at a detector noise well under that.
- **Result (original gate): PASS on `kuka_1` and the six-camera tilted rig (re-measured on its
  eye-in-hand truth); FAIL on the three-camera rig (both of its targets); the coded six-camera
  dataset (eye-in-hand, first measurable): PASS.**

  | Dataset | Views × cameras | Reprojection RMS | Hand-eye (gated) | Rig position, lever arm (not gated) | |
  |---|---|---|---|---|---|
  | `kuka_1` (public, eye-in-hand, chessboard) | 30 × 1 | 0.0977 px | 0.0871 mm, 0.0017° | 0.0871 mm (eye-in-hand: the same) | PASS |
  | six-camera tilted rig, plain ring grid (eye-in-hand) | 19 × 6 | 0.0198 px | 0.0236 mm, 0.0043° | 0.0236 mm (eye-in-hand: the same) | PASS |
  | ~~six-camera tilted rig, plain ring grid (eye-to-hand)~~ | 19 × 6 | 0.0192 px | 0.0530 mm, 0.0045° | 0.0264 mm, 0.39 m | superseded: a wrong-mode truth (below) |
  | three-camera rig, coded hex ring grid, large rings (eye-to-hand) | 8 × 3 | 0.0177 px | **0.293 mm**, 0.0081° | 0.242 mm, 0.42 m | FAIL |
  | three-camera rig, coded hex ring grid, small rings (same cell, second target) | 8 × 3 | 0.0195 px | 0.0594 mm, **0.0181°** | 0.127 mm, 0.42 m | FAIL |
  | six-camera tilted rig, coded ring grid (eye-in-hand) | 20 × 6 | 0.0178 px | 0.0660 mm, 0.0037° | 0.0660 mm (eye-in-hand: the same) | PASS |

  The three-camera rig fails the original gate on the hand-eye, not on the reprojection, and the
  lever-arm-free position does not change that (0.24 mm and 0.13 mm). The replay pipeline is
  exact on it (i). The failure is the detector: its ring centres are pulled towards the
  principal point by the lens's distortion across a large ring (note 2), 0.086 px (large rings)
  and 0.044 px (small) RMS off the true pixels, against 0.025 px on the six-camera rig, and eight
  views do not average a bias out.
  **The six-camera rig is eye-in-hand.** Its rows were first measured with the bench entry's
  configuration, which calibrates it eye-to-hand. That calibration reached 0.119 px only through
  robot-pose corrections of 16° / 43 mm RMS (eye-in-hand needs 0.36° / 2.1 mm), and a replay
  poses the robot at its recorded poses: its views were not the real ones. The real detections
  lie 238 px RMS from the eye-to-hand truth's projection at the recorded poses, 17.7 px from the
  eye-in-hand truth's (the rest is the pose corrections the replay does not apply; measured with
  `real::replay::geometry`). Both replays were self-consistent, and both pass; the eye-in-hand
  row is the measurement of this rig. The coded dataset, calibrated eye-in-hand, converges
  (note 3).
- Measured: 2026-12-12, on etendue commit `df6d99b` (branch `p24d/real-replay`; the six-camera
  rows on the eye-in-hand truth at `55fcad6`, and (i) and σ of the revised gate with
  `replay::diagnose` and `replay::repeatability` at `40c4296`, branch `p24f/cover-study`, a
  release build), calibration-rs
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
#   ETENDUE_REPLAY_NOISE_PX=<σ per axis> ETENDUE_REPLAY_SEEDS=<n>: true pixels plus noise (16 seeds)
# the revised gate's σ: a second render of the replay's views at another seed, each camera at
# the replay's exposure (photometric.json with `exposure` fixed from photometric_report.json)
etendue render replay/<rig>/scene.json replay/<rig>/baked.json --photometric <fixed> \
  --camera <cam> --samples 256 --seed 1 --ambient 1 -o pair/<rig>
ETENDUE_REPLAY_OUT=replay/<rig> ETENDUE_REPLAY_RUN=runs/<rig> ETENDUE_REPLAY_PAIR=pair/<rig> \
  cargo test --release -p etendue-cli --lib replay::repeatability -- --ignored --nocapture
#   and replay::diagnose::gt_pixel_closure with ETENDUE_REPLAY_NOISE_PX=repeat: σ_t, σ_r
# a kept replay calibration judged again by the closure check as it stands, no rendering
ETENDUE_REPLAY_OUT=replay/<rig> ETENDUE_REPLAY_TRUTH=runs/<rig> ETENDUE_REPLAY_TAGS=run_off,run_on \
  cargo test -p etendue-cli --lib replay::rejudge -- --ignored --nocapture
```

`replay_report.json`'s `closure` holds the check (since 2026-12-13 the rotation and translation
it judges are `handeye_invariant_deg` and `handeye_invariant_mm`; `handeye_deg`, `handeye_mm` are
the hand-eye error as calibrated); its `calibration` holds
`handeye`, `handeye_position_mm`, `handeye_lever_m`, `reference_camera`,
`principal_point_rotation_deg` and `handeye_invariant`. The cell, `examples/cell_closure.json`:
- **light:** an ambient white environment of 1 W/(m²·sr), table dark (power 0, placed at the
  rig), so no geometry is assumed about where a real table would stand;
- **target:** matte, white 0.8, black 0.04, no specular, no cover; the manifest's board where
  calibration-rs's target frame puts it;
- **sensor:** a generic 5 µm sensor, f/8, focused at the median target depth, noise off (each
  pixel its mean electrons, 8-bit), automatic exposure filling 95 % of the well.

The private manifests are calibration-rs's bench entries, the images and poses where they lie.
Their configuration changes are the bench's (pinhole, Brown–Conrady 5 with `k3`, `p1`, `p2`
fixed; a Scheimpflug sensor and a stated cover on the six-camera rig, which the replay replaces
with no cover), eye-to-hand for the three-camera rig and eye-in-hand for the six-camera rig (the
bench entry's eye-to-hand is wrong for it, above). The real runs:

| Dataset | Real reprojection RMS | Points | Note |
|---|---|---|---|
| `kuka_1` | 0.152 px | 14 280 | |
| six-camera, plain (eye-in-hand) | 0.119 px | 25 880 | 19 of 20 views |
| six-camera, coded (eye-in-hand) | 0.169 px (0.134 px mean) | 14 988 | 20 views; calibration-rs's verdict: warn (one view's mean residual above 3σ̂ for two cameras) |
| ~~six-camera, plain (eye-to-hand)~~ | 0.119 px | 25 880 | superseded; the final solve stopped on its iteration budget |
| three-camera, large rings | 0.098 px | 1 241 | |
| three-camera, small rings | 0.101 px | 2 945 | |

## Results

Errors of the replay's calibration against its truth (estimate − truth; the worst camera). The
six-camera column is its eye-in-hand replay; the superseded eye-to-hand one gave 0.0192 px,
hand-eye 0.0045° and 0.053 mm, rig position 0.026 mm, 57 780 of 77 013 features.

| | `kuka_1` | six-camera | three-camera, large | three-camera, small | six-camera, coded |
|---|---|---|---|---|---|
| reprojection RMS (per axis) | 0.0977 (0.0691) px | 0.0198 (0.0140) px | 0.0177 (0.0125) px | 0.0195 (0.0138) px | 0.0178 (0.0126) px |
| features detected / expected | 14 280 / 14 280 | 63 264 / 90 795 | 1 239 / 1 462 | 2 963 / 3 360 | 21 343 / 25 217 |
| detections against true pixels, RMS | 0.098 px | 0.025–0.028 px | 0.082–0.089 px | 0.042–0.046 px | 0.059–0.062 px |
| `fx`, `fy` | 0.126 px | 0.166 px | 0.817 px | 0.418 px | 0.442 px |
| `cx`, `cy` | 0.103 px | 0.253 px | 0.354 px | 0.218 px | 0.372 px |
| `k1`, `k2` | 5.4e-4 | 2.6e-3 | 2.6e-3 | 2.3e-3 | 4.6e-3 |
| tilt | — | 0.0032° | — | — | 0.0079° |
| camera in the rig | — | 0.014°, 0.027 mm | 0.013°, 0.090 mm | 0.026°, 0.041 mm | 0.021°, 0.067 mm |
| hand-eye (gated) | 0.0017°, 0.087 mm | 0.0043°, 0.024 mm | 0.0081°, 0.293 mm | 0.0181°, 0.059 mm | 0.0037°, 0.066 mm |
| rig position (not gated) | 0.087 mm | 0.024 mm | 0.242 mm | 0.127 mm | 0.066 mm |
| lever arm (base to rig) | — | — (eye-in-hand) | 0.42 m | 0.42 m | — |
| target pose | 0.0013°, 0.006 mm | 0.0002°, 0.003 mm | 0.0015°, 0.018 mm | 0.0009°, 0.009 mm | 0.0006°, 0.020 mm |

On the six-camera rig's real geometry two cameras find only 36–41 % of the rings they see
(the others 85–88 %); the closure passes regardless.

Images: no pixel saturated. Paper 96–171 DN, ink 4.6–8.5 DN, Michelson contrast 0.90–0.91
(the paper is lit by the environment only, the exposure set by the brighter background).

## 2026-12-13: calibration-rs 1.2.0, the distortion-aware ring-grid pass off and on

The three-camera rig's two targets re-measured on calibration-rs 1.2.0 (P26a), whose
`detector.ringgrid.distortion_aware` detects each camera's rings again through its first
calibration's lens and calibrates again (note 2's camera-aware pass). The real runs were
calibrated again (`etendue real calibrate`, the record's configuration changes): 1.2.0's real
calibrations equal 1.1.0's in every number (only the export's image root differs, the run's
folder). Each was replayed in `examples/cell_closure.json` (Blender 5.2.2, Cycles, Metal,
256 samples per pixel), and the same rendered images calibrated with the option off and on
(`real::replay::recalibrate`, `ETENDUE_REPLAY_DETECTOR='{"ringgrid":{"distortion_aware":{}}}'`
for on, both detecting afresh). The verdicts in this section are the revised gate's of
2026-12-12; the restated rotation criterion's are in the next section. σ_t and σ_r are the record's (the 1.1.0 renders' repeatability,
plain detections): 0.0109 mm, 0.00213° (large rings), 0.0071 mm, 0.00145° (small). **The "on"
columns' error / σ and verdicts use the same σ: the repeatability of plain detections, not
re-measured through the lens.** Gate (ii) as above. The detections' tangential RMS (the part of
their error across the radius from the principal point) is given off and on; the radial pull is
the mean radial offset.

Measured on etendue commit `d569a71` (branch `p26a/calibration-rs-1.2`, a release build; the
same code is `e9d1ae0` after the branch was rebased onto P25b), calibration-rs 1.2.0, Apple M4
Pro, with another job's renders and builds on the machine (load about 40 on 12 cores): the run
times are of a loaded machine. The rows predate P25b's replay changes: its image blur exists now,
off in the closure cell, and its default supersampling does not apply with the blur off, so the
replay renders the same images.

The reference camera's `cx`, `cy` error is cam0's, signed; the rig's frame is that camera's, and
an error δc in its principal point is absorbed by a rotation of the rig of δc/f (about x by
δcy/fy, about y by −δcx/fx), which the hand-eye takes. **Not gated**: the hand-eye rotation with
the reference camera's δc/f removed, the norm of the rotation-vector difference between the
gated hand-eye rotation error and that rotation (a characterisation, worked out from the kept
results; the gated column and the verdicts are as measured).

| | large rings, 1.1.0 | large rings, 1.2.0 off | large rings, 1.2.0 on | small rings, 1.1.0 | small rings, 1.2.0 off | small rings, 1.2.0 on |
|---|---|---|---|---|---|---|
| features detected / expected | 1 239 / 1 462 | 1 239 / 1 462 | 1 287 / 1 462 | 2 963 / 3 360 | 2 963 / 3 360 | 3 153 / 3 360 |
| detections against true pixels, RMS | 0.082–0.089 px | 0.082–0.089 px | 0.026–0.027 px | 0.042–0.046 px | 0.042–0.046 px | 0.021–0.022 px |
| their mean radial offset (towards the principal point) | −0.07 px | −0.065 to −0.076 px | −0.017 to −0.020 px | — | −0.030 to −0.037 px | −0.008 to −0.010 px |
| tangential RMS | — | 0.025–0.031 px | 0.011–0.012 px | — | 0.016–0.018 px | 0.013–0.015 px |
| reprojection RMS (per axis) | 0.0177 (0.0125) px | 0.0175 (0.0124) px | 0.0148 (0.0105) px | 0.0195 (0.0138) px | 0.0195 (0.0138) px | 0.0188 (0.0133) px |
| `fx`, `fy` | 0.817 px | 0.820 px | 0.204 px | 0.418 px | 0.418 px | 0.159 px |
| `cx`, `cy` (worst camera) | 0.354 px | 0.352 px | 0.175 px | 0.218 px | 0.218 px | 0.195 px |
| reference camera's `cx`, `cy` | — | +0.038, +0.050 px | +0.164, +0.175 px | — | +0.207, −0.127 px | +0.195, −0.068 px |
| `k1`, `k2` | 2.6e-3 | 2.6e-3 | 2.0e-3 | 2.3e-3 | 2.3e-3 | 1.4e-3 |
| camera in the rig | 0.013°, 0.090 mm | 0.013°, 0.090 mm | 0.016°, 0.043 mm | 0.026°, 0.041 mm | 0.026°, 0.041 mm | 0.023°, 0.038 mm |
| hand-eye (gated) | 0.0081°, 0.293 mm | 0.0077°, 0.292 mm | 0.0167°, 0.123 mm | 0.0181°, 0.059 mm | 0.0181°, 0.059 mm | 0.0149°, 0.020 mm |
| its rotation as the reference camera's δc/f | — | 0.0050° | 0.0192° | — | 0.0194° | 0.0166° |
| hand-eye rotation, the reference camera's δc/f removed (not gated) | — | 0.0031° | 0.0029° | — | 0.0015° | 0.0019° |
| rig position (not gated) | 0.242 mm | 0.243 mm | 0.036 mm | 0.127 mm | 0.127 mm | 0.032 mm |
| target pose | 0.0015°, 0.018 mm | 0.0013°, 0.017 mm | 0.0004°, 0.004 mm | 0.0009°, 0.009 mm | 0.0009°, 0.009 mm | 0.0005°, 0.002 mm |
| error / σ (t, r) | 27, 3.8 | 27, 3.6 | 11, 7.8 | 8.4, 12 | 8.4, 12 | 2.8, 10 |
| first pass: cameras through the lens, fallbacks | — | — | 3 of 3, none | — | — | 3 of 3, none |
| calibration run time | — | 41 s | 208 s (5.1×) | — | 68 s | 256 s (3.7×) |
| (ii) | **FAIL** | **FAIL** | **FAIL** | **FAIL** | **FAIL** | **FAIL** |

- **Off, 1.2.0 is 1.1.0.** The small rings' replay is the record's to every printed digit; the
  large rings' moves by 0.0004° and 0.001 mm with the same features: a GPU render is not
  bit-identical from run to run (the cover study's note), and the real calibration did not move.
- **On, the radial pull is mostly gone**: the mean radial offset falls fourfold (−0.07 to
  −0.019 px on the large rings), as calibration-rs measured on ideal images of these views, and
  the parameters the pull moved follow: the focal lengths (0.82 to 0.20 px, 0.42 to 0.16 px),
  the worst camera's principal point, the rig's position in the base (0.24 to 0.036 mm, 0.13 to
  0.032 mm), the target pose. Through the lens 4–6 % more rings are found.
- **The hand-eye rotation is not closed.** It is 0.0167° (large) and 0.0149° (small) from the
  truth, over max(0.01°, 3σ_r) on both, so (ii) fails on both with the option on as off. The
  large rings' gated translation, 0.123 mm, is that rotation times the lever arm (the table
  above); the lever-arm-free position is 0.036 mm. On the large rings the rotation error doubles
  with the option on (0.0077° off).
- **The gated rotation is the reference camera's principal-point error.** The rig's frame is
  cam0's, and the rotation a principal-point error δc implies (δc/f) is most of the hand-eye
  rotation error in every row: take it out and 0.0015–0.0031° is left, off and on, on all three
  datasets. With the option the large rings' reference camera's principal point moved from
  0.06 px to 0.24 px off its truth (+0.164, +0.175 px), while the worst camera's improved from
  0.352 to 0.175 px: the option makes the cameras better on the whole and the reference camera
  worse. The solver's own covariance couples the two: the correlation of cam0's `cx`, `cy` with
  the hand-eye's rotation about x and y is 0.48–0.79 on the three-camera rig and 0.77–0.88 on the
  six-camera one. With the option on, the large rings' cam0 `cx` is 0.164 px off at a stated σ
  of 0.048 px (3.4σ): a bias, not noise. The reference camera's principal point is poorly
  pinned by eight views. Ruled out, on the large rings: a tangential pattern in the detections
  (their mean signed tangential offset is at most 0.0003 px with the option on and 0.0016 px
  off, and the roll it would imply about 1e-5 rad; what is left of the detection error with the
  option on is unstructured, 0.0105–0.0115 px RMS, plus a common x shift in every camera,
  −0.0065 to −0.0114 px on and −0.0035 to −0.0074 px off), the first calibration's
  lens being kept in the result (its cam0 principal point is +0.038, +0.050 px off, the result's
  +0.164, +0.175 px), and the comparison using the wrong lens (each camera's detections are
  compared through the lens the result used).
- **On ideal images** (measured outside this repository, on ideal analytic images of the same
  views, noise-free, with a pre-release of the pass; calibration-rs's own notes carry the table,
  and it is not reproducible from etendue) the large rings closed: 0.0012°, 0.064 mm, detections
  0.021–0.023 px. Off, the renders' tangential RMS is close to those images' (large rings
  0.025–0.031 px against 0.024–0.030 px; small 0.016–0.018 px against 0.011–0.013 px); on, the
  ideal images' falls to 0.002 px and the renders' only to 0.011–0.012 px (small rings
  0.013–0.015 px). That residual's cause (the render's sampling, its 8-bit quantisation, or the
  lens-mapped fit's response to them) was not investigated; what the data show is that it moves
  the reference camera's principal point, which eight views pin poorly, and the hand-eye
  rotation follows it.
- **Run time**: the calibration with the option takes 3.7 and 5.1 times as long (fresh
  detection both ways), near calibration-rs's "about four times".

**Characterisation (no gate): the large rings with the principal points held at their truth.**
The same rendered images calibrated again, with every camera's `cx`, `cy` held
(`camera.fix.intrinsics = ["cx", "cy"]`, which holds the initial value) and seeded at the truth
through a device spec (its focal length the truth's mean of `fx`, `fy`, free in the solve).
Measured on the code of `89a86ad` (its working tree before a file split and doc edits; the
calibration path is `e9d1ae0`'s) with `real::replay::recalibrate`, the replay's plain detections
from its cache.
The prediction from the reference camera's δc/f: a rotation near 0.003° and a translation near
the lever-arm-free position.

| | off | off, `cx`, `cy` at truth | on | on, `cx`, `cy` at truth |
|---|---|---|---|---|
| hand-eye (as gated) | 0.0077°, 0.292 mm | 0.0033°, 0.268 mm | 0.0167°, 0.123 mm | **0.0004°, 0.039 mm** |
| rig position | 0.243 mm | 0.247 mm | 0.036 mm | 0.039 mm |
| `fx`, `fy` (worst camera) | 0.820 px | 0.754 px | 0.204 px | 0.204 px |
| reprojection RMS | 0.0175 px | 0.0177 px | 0.0148 px | 0.0149 px |

With the option on and the principal points held, the hand-eye rotation falls from 0.0167° to
0.0004° and the translation to the rig position's 0.039 mm, inside (ii)'s limits; off, the
rotation falls to 0.0033° and the translation stays 0.27 mm, the focal lengths' bias. The
principal point is what the rotation carries; the focal lengths' bias, which carries the
translation off, is what the option removes.

**Exercise (no gate): a distortion-aware real run, replayed.** The large rings' real run
calibrated with the option (`real calibrate --config`, the record's changes plus the
`[detector]` table: 8 of 8 views, every camera re-detected through its lens) and replayed end to
end in the closure cell with it (`real replay`, the same build): its views, rebuilt from the plain
detections, are the result's (checked against its `diagnostics.image_manifest`), and the replay
calibrates through the lens. Against that run's own truth, whose σ was not measured: detections
0.026–0.028 px, reprojection 0.0148 px, hand-eye 0.0962 mm, 0.0086°.

**The six-camera tilted rig, coded ring grid (eye-in-hand)**, the same way: the real run
calibrated again on 1.2.0 (its configuration changes and device spec; Scheimpflug sensors, the
stated cover, which the replay replaces with none), replayed in the closure cell, the same images
calibrated off and on. Its real run moves a little on 1.2.0: 14 954 points, mean residual
0.1333 px, against 14 988 and 0.1339 px on 1.1.0 (verdict warn on both). σ_t, σ_r are the
record's, 0.0004 mm, 0.00062°: the repeatability of plain detections, used for the "on" column
too. Measured on `d569a71`, the machine nearly idle by then.

| | 1.1.0 | 1.2.0 off | 1.2.0 on |
|---|---|---|---|
| features detected / expected | 21 343 / 25 217 | 21 352 / 25 217 | 23 000 / 25 217 |
| detections against true pixels, RMS | 0.059–0.062 px | 0.059–0.063 px | 0.021–0.022 px |
| their mean radial offset | — | −0.046 to −0.049 px | −0.010 to −0.012 px |
| tangential RMS | — | 0.014–0.016 px | 0.013–0.014 px |
| reprojection RMS (per axis) | 0.0178 (0.0126) px | 0.0179 (0.0127) px | 0.0168 (0.0119) px |
| `fx`, `fy` | 0.442 px | 0.456 px | 0.084 px |
| `cx`, `cy` (worst camera) | 0.372 px | 0.365 px | 0.194 px |
| reference camera's `cx`, `cy` | — | −0.061, −0.060 px | −0.039, +0.097 px |
| `k1`, `k2` | 4.6e-3 | 5.9e-3 | 3.5e-3 |
| tilt | 0.0079° | 0.0081° | 0.0041° |
| camera in the rig | 0.021°, 0.067 mm | 0.021°, 0.066 mm | 0.015°, 0.022 mm |
| hand-eye (gated) | 0.0037°, 0.066 mm | 0.0039°, 0.067 mm | 0.0066°, 0.014 mm |
| its rotation as the reference camera's δc/f | — | 0.0043° | 0.0052° |
| hand-eye rotation, the reference camera's δc/f removed (not gated) | — | 0.0015° | 0.0016° |
| target pose | 0.0006°, 0.020 mm | 0.0007°, 0.019 mm | 0.0002°, 0.0005 mm |
| error / σ (t, r) | 165, 6.0 | 169, 6.3 | 36, 11 |
| first pass: cameras through the lens, fallbacks | — | — | 6 of 6, none |
| calibration run time | — | 293 s | 1 581 s (5.4×) |
| (ii) | PASS (on the floor) | **PASS** (on the floor) | **PASS** (on the floor) |

With the option the coded grid's bias, which note 3 left uninvestigated, turns out to be mostly
the same radial pull (−0.047 to −0.011 px mean), and its focal lengths' error falls fivefold.
As on the three-camera rig, the hand-eye translation improves and the rotation does not
(0.0039° to 0.0066°), here still under the floor; with the reference camera's δc/f removed it is
0.0015° and 0.0016°.

## 2026-12-13: the rotation criterion restated

**The restated criterion** (the owner's decision of 2026-12-13, after the measurements of the
section above): in (ii) the hand-eye rotation is judged on the principal-point-invariant rotation
error, against max(0.01°, 3σ_r); the reprojection RMS, the translation (as gated before) and (i)
are unchanged. The invariant error is `real::replay::principal_point`: the reference camera's
principal-point error δc (estimate − truth, px) with the truth's focal lengths gives the turn
ω = (δcy/fy, −δcx/fx, 0) rad (calibration-rs's camera frame, `cam_estimate_R_cam_truth ≈ exp([ω]×)`);
it is composed back onto the estimated hand-eye (eye-to-hand `exp(−[ω]×) · rig_se3_base`,
eye-in-hand `gripper_se3_rig · exp([ω]×)`), and the error of the result against the truth is the
invariant rotation (its angle) and the translation with the turn removed (its distance, not gated).
A first-order correction, in δc/f and near the axis; unit-tested on an injected principal-point
shift (removed exactly, the rest within 2e-3 of δc on a 0.02 rad field) and a closure whose raw
rotation fails and invariant passes.

**Re-evaluated without re-rendering**: the 1.2.0 replay calibrations kept from the section above
(off and on, three-camera rig's two targets and the six-camera coded dataset), judged again with
`real::replay::rejudge` (their exports against the real runs', no calibration); the gated columns
reproduce the section above to every printed digit, and the invariant rotations its characterisation
(0.0015–0.0031°). `kuka_1` was re-run end to end on 1.2.0 (`real calibrate`, `real replay` in
`examples/cell_closure.json`, Blender 5.2.2, 256 samples, a release build): the same closure as
the record's 1.1.0 row (0.0977 px, 0.0871 mm, 0.0017°), all 14 280 features. σ_t and σ_r are the
record's (the 1.1.0 renders' repeatability of plain detections), used for the "on" columns too, as
above. With these pose sets every limit is the absolute floor, 0.1 mm and 0.01° (3σ is at most
0.045 mm and 0.0064°).

Measured on etendue commit `290a17a` (branch `p26c/gates-restated`; the kept calibrations made
at `d569a71`), calibration-rs 1.2.0, Apple M4 Pro.

| | `kuka_1` | large rings off | large rings on | small rings off | small rings on | six-camera coded off | six-camera coded on |
|---|---|---|---|---|---|---|---|
| reprojection RMS | 0.0977 px | 0.0175 px | 0.0148 px | 0.0195 px | 0.0188 px | 0.0179 px | 0.0168 px |
| reference camera's `cx`, `cy` error | −0.103, −0.045 px | +0.038, +0.050 px | +0.164, +0.175 px | +0.207, −0.127 px | +0.195, −0.068 px | −0.061, −0.060 px | −0.039, +0.097 px |
| its turn, δc/f | 0.0031° | 0.0050° | 0.0192° | 0.0194° | 0.0166° | 0.0043° | 0.0052° |
| hand-eye rotation as calibrated (not gated) | 0.0017° | 0.0077° | 0.0167° | 0.0181° | 0.0149° | 0.0039° | 0.0066° |
| **hand-eye rotation, principal-point-invariant (gated)** | **0.0016°** | **0.0031°** | **0.0029°** | **0.0015°** | **0.0019°** | **0.0015°** | **0.0016°** |
| **hand-eye translation (gated)** | **0.087 mm** | **0.292 mm** | **0.123 mm** | **0.059 mm** | **0.020 mm** | **0.067 mm** | **0.014 mm** |
| translation with the turn removed (not gated) | 0.087 mm | 0.263 mm | 0.029 mm | 0.135 mm | 0.032 mm | 0.067 mm | 0.014 mm |
| rig position, lever-arm-free (not gated) | 0.087 mm | 0.243 mm | 0.036 mm | 0.127 mm | 0.032 mm | 0.067 mm | 0.014 mm |
| lever arm | — (eye-in-hand) | 0.42 m | 0.42 m | 0.42 m | 0.42 m | — (eye-in-hand) | — (eye-in-hand) |
| σ_t, σ_r | 0.0151 mm, 0.00056° | 0.0109 mm, 0.00213° | (the same) | 0.0071 mm, 0.00145° | (the same) | 0.0004 mm, 0.00062° | (the same) |
| limits | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° |
| (ii) as revised (2026-12-12), for history | PASS | FAIL (translation) | FAIL (rotation, translation) | FAIL (rotation) | FAIL (rotation) | PASS | PASS |
| **(ii) restated** | **PASS** | **FAIL** (translation) | **FAIL** (translation) | **PASS** | **PASS** | **PASS** | **PASS** |

`kuka_1` uses only the plain detection (a chessboard: the distortion-aware pass is the ring grid's).

- **The rotation criterion passes everywhere** once the reference camera's turn is removed:
  0.0015–0.0031°, under the 0.01° floor by three times or more, off and on.
- **The three-camera rig's large rings still fail, on the translation**, which the restatement
  leaves as it was: 0.292 mm off (the focal lengths' bias, note 2, not the rotation: with the turn
  removed it is 0.263 mm and the rig position 0.243 mm) and 0.123 mm on. On, the gated translation
  is almost exactly the turn times the lever arm (0.0167° × 0.42 m = 0.122 mm): with the turn
  removed 0.029 mm is left, and the rig position is 0.036 mm. The gate as written judged that
  rotation × lever arm; the translation was restated to be judged without the turn too (next
  section).
- **The small rings pass both ways**: their gated translations (0.059, 0.020 mm) are under the floor.
  Off, removing the turn makes the translation worse (0.135 mm, not gated): the calibration's
  rotation error and its rig-position error partly cancel in the gated translation.
- The six-camera rig is eye-in-hand: a turn about the rig's origin does not move its translation.

## 2026-12-13: the translation criterion restated

**The restated criterion** (the owner's decision of 2026-12-13, after the section above): in (ii)
the hand-eye translation is judged, like the rotation, with the reference camera's
principal-point turn removed (the distance of the same corrected hand-eye whose angle is the
invariant rotation, `real::replay::principal_point`), against the unchanged limit
max(0.1 mm, 3σ_t). The translation as calibrated and the rig position are reported, not gated.
Eye-in-hand the turn about the rig's origin leaves the translation as it was; eye-to-hand it
removes the turn × lever arm that the translation as calibrated carries.

**Re-judged without re-rendering or calibrating**: the same kept 1.2.0 replay calibrations and
`kuka_1`'s 1.2.0 replay as the section above, with `real::replay::rejudge` on the closure check
as it now stands (`Closure::of`, commit `096bff1`, branch `p26d/gates-restated-2`). Every number
is the section above's; only the gated translation row and the verdicts change. Limits are the
absolute floor everywhere (3σ_t is at most 0.045 mm).

| | `kuka_1` | large rings off | large rings on | small rings off | small rings on | six-camera coded off | six-camera coded on |
|---|---|---|---|---|---|---|---|
| reprojection RMS | 0.0977 px | 0.0175 px | 0.0148 px | 0.0195 px | 0.0188 px | 0.0179 px | 0.0168 px |
| reference camera's turn, δc/f | 0.0031° | 0.0050° | 0.0192° | 0.0194° | 0.0166° | 0.0043° | 0.0052° |
| hand-eye rotation as calibrated (not gated) | 0.0017° | 0.0077° | 0.0167° | 0.0181° | 0.0149° | 0.0039° | 0.0066° |
| **hand-eye rotation, turn removed (gated)** | **0.0016°** | **0.0031°** | **0.0029°** | **0.0015°** | **0.0019°** | **0.0015°** | **0.0016°** |
| hand-eye translation as calibrated (not gated) | 0.087 mm | 0.292 mm | 0.123 mm | 0.059 mm | 0.020 mm | 0.067 mm | 0.014 mm |
| **hand-eye translation, turn removed (gated)** | **0.087 mm** | **0.263 mm** | **0.029 mm** | **0.135 mm** | **0.032 mm** | **0.067 mm** | **0.014 mm** |
| rig position, lever-arm-free (not gated) | 0.087 mm | 0.243 mm | 0.036 mm | 0.127 mm | 0.032 mm | 0.067 mm | 0.014 mm |
| σ_t, σ_r | 0.0151 mm, 0.00056° | 0.0109 mm, 0.00213° | (the same) | 0.0071 mm, 0.00145° | (the same) | 0.0004 mm, 0.00062° | (the same) |
| limits | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° | 0.1 mm, 0.01° |
| (ii) as revised (2026-12-12), for history | PASS | FAIL (translation) | FAIL (rotation, translation) | FAIL (rotation) | FAIL (rotation) | PASS | PASS |
| (ii), rotation restated (translation as calibrated), for history | PASS | FAIL (translation) | FAIL (translation) | PASS | PASS | PASS | PASS |
| **(ii) restated (rotation and translation, turn removed)** | **PASS** | **FAIL** (translation) | **PASS** | **FAIL** (translation) | **PASS** | **PASS** | **PASS** |

- **The three-camera rig fails with the distortion-aware pass off, on both targets**: 0.263 mm
  (large rings) and 0.135 mm (small rings) with the turn removed. Both are the ring detector's
  radial pull on the focal lengths (note 2): the rig positions, free of any rotation, are
  0.243 and 0.127 mm.
- **The small rings off passed before and fail now.** As calibrated their translation was
  0.059 mm: the calibration's rotation error and its rig-position error partly cancelled in it.
  With the turn removed the cancellation goes and the rig-position error shows.
- **With the option on, both three-camera targets pass**: 0.029 mm and 0.032 mm, near their rig
  positions (0.036, 0.032 mm); the large rings' 0.123 mm as calibrated was the turn × the lever
  arm.
- `kuka_1` and the six-camera rig are eye-in-hand: the turn leaves their translations unchanged
  and their verdicts with them.

## Characterisation: the six-camera rig over the light table (no gate)

**Superseded** by the cover study ([g24_5_cover_study.md](g24_5_cover_study.md)), which
re-measures it on the rig's eye-in-hand truth: this section's views come from the wrong-mode
(eye-to-hand) truth, so they are not the real cell's (above). Kept as it was measured.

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
2. **The three-camera rig: why it fails — ring centres pulled by the lens's distortion.** Both
   of its targets are coded hex ring grids, one with large rings and one with small. The rings
   are large on the sensor: outer diameter 40 px (large rings) and 26 px (small) on average,
   against 18 px on the six-camera rig. The reprojection RMS (0.018 px) is far below the
   detections' error, so the error is systematic: the solve absorbs it into the focal lengths
   (all three up by 0.4–0.8 px) and the hand-eye.

   **The cause** (the G24.4 investigation; its harness, an ideal analytic image of the views and
   a ring-by-ring comparison, was not kept, and the evidence is stated here). It is
   not the render: an ideal analytic image of the same views gives the same detector error
   (0.088 px against the render's 0.086 px RMS, per-ring correlation 0.98), and 0.004 px with
   the distortion set to zero. calibration-rs 1.1.0 calls ringgrid's photometric centre fit
   without a camera model, and a board homography plus a per-marker affine map cannot follow the
   distortion's curvature (`k1` ≈ −0.36) across a ring of about 40 px: the centres are pulled
   towards the principal point, −0.07 px radially on average, from −0.02 px near the centre to
   −0.12 px at the image's edge. The pull grows with the ring's size on the sensor: 0.024,
   0.044 and 0.086 px RMS for the six-camera rig (its eye-to-hand replay) and the small and the
   large rings. Not defocus: at f/64 the large rings give the same (0.083–0.090 px, hand-eye
   0.32 mm, 0.0095°; measured on `33ff66d`). More views, or a second sphere radius, reduce the
   noise-driven error (the focal length's from 0.105 to 0.025 px) but not the bias: 0.25–0.33 mm
   of hand-eye for every pose set simulated. The remedy the owner chose is smaller ring
   features on strongly distorting lenses (in calibration-rs's backlog); a camera-aware
   detection pass is noted there as an alternative, not planned.

   **Check A: the pipeline is exact on this rig** (gate (i)). The replay calibrated exactly as
   `real replay` does it (calibration-rs's dataset runner, the run's configuration changes, the
   replay's detection cache), with each feature the detector found carrying its ground-truth
   pixel (the projection of the ring's centre) instead of the detector's: the same views, the
   same features, the same geometry. With the detector's own pixels the same harness gives the
   replay's closure to every digit.

   | | features | reprojection RMS | hand-eye | rig position | worst `fx`, `fy` |
   |---|---|---|---|---|---|
   | three-camera, large rings | 1 239 | 4.7e-8 px | 3.9e-7 mm, 2.6e-7° | 1.4e-7 mm | 4.7e-7 px |
   | three-camera, small rings | 2 963 | 7.0e-8 px | 2.1e-7 mm, 2.9e-8° | 9.6e-8 mm | 1.5e-6 px |
   | `kuka_1` (control) | 14 280 | 1.1e-8 px | 8.9e-8 mm, 9.4e-9° | 8.9e-8 mm | 8.1e-8 px |
   | six-camera, eye-in-hand (control) | 63 264 | 5.0e-7 px | 7.8e-7 mm, 2.4e-7° | 7.8e-7 mm | 1.1e-5 px |

   So the failure is entirely the detector: nothing in the scene, the render's geometry, the
   dataset or the calibration's observability loses accuracy. (The noise-only seeds that first
   stood here, 8 seeds at 0.0177 and 0.03 px per axis, are replaced by the 16-seed σ_t, σ_r of
   the revised gate, at the top.)

   **Check B: the ring's perspective** (measured before the cause above was found). For every
   detected ring, the ring's outer and inner edges were projected through the calibrated model
   and fitted with conics; the detection's offset from the true pixel was compared with each
   ellipse's centre offset and with the projective centre of the two conics. The projective
   centre is off the projected centre by under 5e-5 px RMS, so a projective-centre estimator
   has no perspective bias to leave here. The inner edge's ellipse-centre offset correlated with
   the detector's error at slope 1.0–1.1 (0.41–0.53 correlation), and was read then as a
   quarter of its variance on the large rings. That reading is probably confounded with the
   radial pull: both offsets grow towards the image's edge and lie roughly along the radius
   there. It is not a separate cause.

   **What calibration-rs does about it.** The replay detects as the bench configuration does,
   with `center_method = "photometric"` (`vision-calibration-detect` 1.1.0, ringgrid 0.19): the
   projective centre from the inner and outer conics, then each marker fitted photometrically
   through the board homography refined locally, without the camera's distortion. Its
   alternative, `center_method = "ellipse"` (projective centre, no photometric fit), on the same
   large-ring images: detections 0.210 px RMS, replay reprojection 0.176 px, hand-eye 0.096 mm
   and 0.138°: worse on every count.

   No gate is relaxed by the replay; it reports what calibration-rs's detector does on this
   cell's images. With 8 views the hand-eye takes the bias whole.
3. **The coded six-camera dataset.** First calibrated with the bench entry's configuration,
   eye-to-hand, which is the wrong mode for this rig: the solve diverged (observability check
   failed; reprojection RMS about 4e20 px), with `vcal run` 1.1.0 as with `etendue real
   calibrate`, and this record called it "not measurable". Eye-in-hand it converges (20 views,
   14 988 points, 0.169 px; calibration-rs's verdict warn: one view's mean residual above 3σ̂ in
   two cameras), and its replay passes the original gate (0.0178 px, 0.066 mm, 0.0037°). The
   only calibration-rs finding left is that the wrong mode failed with a reprojection RMS of
   4e20 px instead of a typed reason. Its detections are 0.059–0.062 px from the true pixels,
   more than the plain grid's (0.025–0.028 px) on the same rig, and almost all of it is bias
   (repeatability 0.0044 px per axis against 0.043 px in all); its hand-eye error, 0.066 mm, is
   165 σ_t yet under the absolute floor. What makes the coded grid's rings more biased here was
   not investigated.
4. **`kuka_1`** passes by 2 % on the reprojection RMS: calibration-rs's chessboard detector
   finds the replay's corners 0.098 px RMS from their true pixels, as noisy as the reprojection
   RMS itself. The real run's is 0.152 px.
