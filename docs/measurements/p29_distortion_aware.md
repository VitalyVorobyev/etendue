# P29: distortion-aware ring detection, for the real rigs and in `etendue calibrate`

**In short.**
- **The question.** P29 step 4 found calibration-rs 1.5.0's photometric ring centres pulled toward
  the image centre by the lens distortion, a pull the calibration absorbs. calibration-rs's own
  remedy, `detector.ringgrid.distortion_aware`, was not used by the real runs and was not reachable
  from `etendue calibrate`. The owner's decision: wire it "if that is the recommended procedure for
  the real setup".
- **Verdict: recommended, with conditions, for the three-camera rig; not shown for the six-camera
  rig** (below). calibration-rs ships it opt-in and says its gain on real captures is not yet
  shown. On every real capture here the centres move as the mechanism predicts. The one accuracy
  check real data allows here, the same rig calibrated from its two targets (two ring sizes),
  improves on the three-camera rig: the two targets' focal lengths disagree by 0.60 px (median
  camera) with plain detections and by 0.04 px with the pass. On the six-camera rig the two
  targets disagree far beyond the pull either way (principal point 2.5 px, hand-eye 0.28°), and
  the focal disagreement grows with the pass (0.67 → 0.94 px): that check cannot show the gain
  there, and does not. The reprojection error does not improve (it cannot show the bias) and is
  not evidence either way.
- **Wired.** `etendue calibrate --distortion-aware`, and a procedure's `"distortion_aware": true`,
  run calibration-rs's own distortion-aware detection around etendue's procedures. Off by default:
  no gate's number moves. On P29 step 4's rendered rigs it reproduces calibration-rs's own run:
  model error against the truth 0.0149–0.0175 px (three cameras) and 0.0644–0.0719 px (six cameras), mean
  2-D, against step 4's 0.015–0.017 and 0.065–0.072.
- **Turned on** in the station's procedures and the three-camera real configurations (local,
  git-ignored); the six-camera real configurations stay plain, a distortion-aware copy beside
  them, for the architect to decide.

## Part 1: is it the recommended procedure for the real set-up?

### What calibration-rs 1.5.0 says

Read from its released crates (`vision-calibration-dataset` `spec.rs`,
`vision-calibration-pipeline` `dataset_runner/distortion_aware`) and its repository at tag
`v1.5.0` (ADR 0038, `docs/notes/ringgrid-bias.md`).

- **Default: off.** `detector.ringgrid.distortion_aware` is an empty table; absent means one plain
  detection. No default changes in 1.5.0.
- **What it does.** A run calibrates once from the plain detections, builds each camera's lens
  (projection, distortion, sensor) from that calibration, detects every image of the camera again
  through it, and calibrates again with the same configuration. The second calibration is the
  result; the first is recorded (`first_pass`). One iteration: a lens off by a fraction of a pixel
  moves a mapped centre by about a thousandth of a pixel.
- **For which targets.** Ring grids only, with ellipse or photometric centres. Ellipse centres are
  then fitted in the undistorted frame; photometric centres are still fitted in the image, through
  the best projective map of the marker's undistorted neighbourhood, so a part of the pull remains
  (about −0.019 px at 20 px rings on etendue's replays, growing with the ring's size squared).
- **What it recommends.** Two answers to the pull: rings of at most 18–20 px outer radius in the
  image on such lenses (k1 about −0.35), for new targets; and this pass, for captures already made.
  It is opt-in because "the evidence shows the bias removed as predicted, not a calibration that is
  better by a measure the captures can check". The manifest reference says the gain "is shown on
  synthetic views only; on real captures it is not yet shown".
- **Known limits.**
  - It needs a first calibration: it belongs to a run (`DatasetRun`, `vcal`, a project run); the
    input converters and the single-image detection refuse it.
  - A camera keeps its plain detections when its first calibration fails a quality check, when its
    lens cannot map the image's corners and edge midpoints there and back (`OutsideDomain`), when
    the lens folds inside the image (`Folds`), or when no lens model can be built. A failed second
    calibration leaves the first as the result.
  - It does not by itself improve a hand-eye rotation limited by the reference camera's principal
    point: on etendue's replays the gated rotation got worse on two of three datasets, following
    that camera's principal-point error (δc / f); with it removed, 0.0015–0.0031° in every run, off
    and on.
  - Cost: one plain and four lens-mapped detections per image and a second calibration, about four
    times the run time (3.3–3.7× CPU on its synthetic test; 3.7–5.4× measured downstream).
  - The cover and the blur-coupled centre shift: the documents say nothing about them. The lens map
    is the camera's alone; the cover's refraction and the blur shift stay in the calibration's model,
    unchanged by the pass. The six-camera evidence (the replays, step 4, below) ran with both on.

### What it does on the real captures

The private three-camera and six-camera datasets, through `etendue real calibrate` with the real
runs' configurations (local, git-ignored; the six-camera runs also from their device spec), once
as they are and once with `[detector.ringgrid.distortion_aware]` added. Aggregates only.

| dataset | three-camera, large rings | three-camera, small rings | six-camera, coded rings | six-camera, plain rings |
|---|---|---|---|---|
| views, cameras | 8, 3 | 8, 3 | 20, 6 | 20, 6 |
| lens k1 | −0.36 | −0.36 | −0.41…−0.42 (tilted sensors) | the same |
| points used (plain → aware) | 1241 → 1279 | 2945 → 3155 | 14 954 → 15 436 | 26 271 → 26 689 |
| reprojection, mean 2-D (px) | 0.0443 → 0.0459 | 0.0429 → 0.0466 | 0.1333 → 0.1330 | 0.0962 → 0.0972 |
| reprojection, RMS per axis (px) | 0.0389 → 0.0404 | 0.0369 → 0.0402 | 0.1192 → 0.1186 | 0.0848 → 0.0858 |
| cameras detected through their lens | 3 of 3 | 3 of 3 | 6 of 6 | 6 of 6 |
| quality verdict (plain, aware) | pass, pass | pass, pass | warn, warn (view outliers, as before) | pass, pass (19 of 20 views) |
| run time, plain → aware (s) | 17 → 78 (4.6×) | 18 → 97 (5.4×) | 363 → 2111 (5.8×, machine shared) | 328 → 2281 (7.0×, machine shared) |

How far the calibration moves (aware − plain):

| quantity | three-camera, large | three-camera, small | six-camera, coded | six-camera, plain |
|---|---|---|---|---|
| focal lengths fx, fy (px) | −0.61 … −0.87, every camera | −0.08 … −0.35, every camera | −0.18 … +0.20 | +0.16 … +0.40, every camera |
| the same in the plain run's σ | −1.0 … −1.5 σ | −0.1 … −0.6 σ | −0.5 … +0.5 σ | +0.4 … +1.1 σ |
| principal point (px, worst axis) | 0.68 | 0.39 | 0.49 | 0.57 |
| k1 | +0.002 … +0.003 | +0.003 … +0.004 | −0.001 … −0.007 | −0.002 … +0.001 |
| rig extrinsics (worst camera) | 0.047°, 0.083 mm | 0.051°, 0.096 mm | 0.038°, 0.051 mm | 0.029°, 0.022 mm |
| hand-eye | 0.015°, 0.195 mm | 0.006°, 0.048 mm | 0.012°, 0.048 mm | 0.014°, 0.061 mm |

What moved in the detections (the same marker, aware − plain, matched within 1 px):

| | three-camera, large | three-camera, small | six-camera, coded | six-camera, plain |
|---|---|---|---|---|
| markers compared | 1234 | 2940 | 14 588 | 25 375 |
| mean shift away from the principal point (px) | +0.050 | +0.023 | +0.037 | +0.008 |
| markers moved outward | 95 % | 95 % | 97 % | 90 % |
| per-view isotropic scale of the shift, median | +3.9 × 10⁻⁴ | +1.8 × 10⁻⁴ | +1.6 × 10⁻⁴ | +0.4 × 10⁻⁴ |
| that scale against the marker spacing squared, R² | 0.08 | 0.28 | 0.90 | 0.63 |
| marker spacing in the image (px) | 44–53 | 29–35 | 34–73 | 17–30 |

The calibrations' residuals carry no measurable per-view shrink, before or after: the per-view
offset-and-linear part of the residuals is 0.023 / 0.023 px (three-camera, plain / aware) and
0.055 / 0.055 px and 0.036 / 0.036 px (six-camera, coded and plain), its isotropic scale under
2 × 10⁻⁴. The calibration absorbs
the shrink into the poses, the focal lengths and the distortion, as step 4 found on the renders.

**The two targets of each rig, set against each other.** Each rig was captured with two ring
grids of different ring sizes. The pull grows with the ring's size squared, so plain detections
should calibrate the two targets to different focal lengths, distortion and hand-eye, and a pass
that removes the pull should bring them together. The lens and the rig are the same in both
datasets; the robot poses and the target's mounting are not.

| the two targets' calibrations, difference | three-camera, plain | three-camera, aware | six-camera, plain | six-camera, aware |
|---|---|---|---|---|
| focal length, median camera (px) | 0.60 | 0.04 | 0.67 | 0.94 |
| focal length, worst camera (px) | 0.72 | 0.22 | 1.00 | 1.23 |
| the worst in the two runs' combined σ | 0.87 σ | 0.26 σ | 1.84 σ | 2.30 σ |
| principal point, worst (px) | 0.34 | 0.13 | 2.49 | 2.82 |
| k1, worst | 0.0010 | 0.0009 | 0.0149 | 0.0103 |
| rig extrinsics, worst camera | 0.012°, 0.058 mm | 0.015°, 0.040 mm | 0.20°, 0.255 mm | 0.23°, 0.296 mm |
| the rig in the robot's base (three-camera) / on the flange (six-camera) | 0.043°, 0.330 mm | 0.052°, 0.236 mm | 0.28°, 0.650 mm | 0.29°, 0.718 mm |

### Which of these figures is evidence of accuracy

Real data has no truth.
- **Not evidence.** The reprojection error. Step 4 showed on renders that it stays small while the
  model is 0.06–0.1 px off; here it rises 4–9 % on the three-camera rig and is unchanged on the
  six-camera rig, as calibration-rs measured on these captures before (−9 % to +3 %). The points
  used (more with the pass) are not evidence either, nor the size of the parameters' moves.
- **Evidence of the mechanism, not of accuracy.** The detections move outward, away from the
  principal point, on 90–97 % of the markers, twice as far for the three-camera rig's large rings
  as for its small ones (0.050 against 0.023 px; their sizes squared differ 2.25×), four times as
  far for the six-camera rig's coded rings as for its plain ones (0.037 against 0.008 px; spacing
  34–73 against 17–30 px), and on the six-camera rig the per-view scale of the move follows the
  marker's spacing squared (R² 0.90 and 0.63). That is the sign, the
  size and the scaling of the pull step 4 measured against the truth.
- **Evidence of accuracy, in part.** The agreement of one rig's two targets. The three-camera rig's
  focal lengths disagree by 0.60 px (median camera; each camera in the same direction, about the
  pull's prediction) with plain detections and by 0.04 px with the pass. On its own the plain
  disagreement is within the two runs' σ (0.87 σ at worst, eight views each); its sign on every
  camera and its removal by the pass are what make it evidence. The hand-eye translation agrees
  better too (0.33 → 0.24 mm); its rotation does not (0.043 → 0.052°), as expected of a rotation
  carried by the reference camera's principal point.
  The six-camera rig's two targets cannot show it: they disagree by 2.5 px in a principal point,
  0.20° in a rig camera and 0.28° in the hand-eye with plain detections, many times what the
  pull explains (its moves here are under 0.6 px and 0.03°), and with the pass the focal
  disagreement grows (0.67 → 0.94 px, median camera) while k1's shrinks (0.015 → 0.010). That
  check is dominated by something else, and does not support the pass on that rig.
- **Evidence of accuracy, against a replay's truth.** G24.4 (the replay-closure gate, from
  2026-12-13): replaying the real runs (their calibrations as the truth of a render) passes on the
  three-camera rig's two targets only with the pass on, and on the six-camera coded rig off and on.
- **Not measured.** T1 (the twin's agreement) refuses a distortion-aware run; these datasets have
  no laser frames, so there is no laser-plane consistency to check.

### Verdict: recommended with conditions for the three-camera rig, not shown for the six-camera rig

**The three-camera rig** (k1 −0.36, rings 29–53 px apart in the image, photometric centres):
recommended, because
- on renders of the rig, with the truth, it takes the model's error from 0.06 to 0.015 px, mean
  2-D (step 4); G24.4's replay of its real runs (the replay-closure gate) passes on both targets
  only with the pass on (hand-eye translation, the principal point's turn removed: 0.263 and
  0.135 mm off, 0.029 and 0.032 mm on, against 0.1 mm);
- on the real captures the detections move as the pull predicts, and the rig's two targets come to
  agree in the focal lengths (0.60 → 0.04 px, median camera);
- calibration-rs's own guidance points to it for captures already made, with rings above 18–20 px
  on a lens of k1 ≈ −0.35.

**The six-camera rig** (k1 −0.41…−0.42, tilted sensors, rings 17–73 px apart): the gain is shown on
its renders (model error 0.10 → 0.07 px, mean 2-D; the station's laser planes 0.056 → 0.029 mm,
median, below), and its real detections move as the pull predicts. But no real figure shows it:
G24.4's replay passes off and on, and the two targets' calibrations disagree far beyond what the
pull can explain (principal point 2.5 px, hand-eye 0.28°), a disagreement the pass does not
reduce and in the focal lengths widens (0.67 → 0.94 px, median camera; 1.8 → 2.3 σ at worst).
Something else differs between those two calibrations (the target's print or mounting, the
plain-ring dataset's small rings, a disturbed rig): until that is found, the real six-camera runs
stay plain. The station's simulated six-camera procedure turns it on, where the truth shows it.

Conditions:
1. **Judge a hand-eye rotation with the reference camera's principal point**, as G24.4 does: the
   pass does not improve it and can move it either way with few views.
2. **The cost**: 4.6–5.4× the run time on the three-camera rig, 5.8–7.0× on the six-camera rig
   (a shared machine).
3. **Its accuracy on real captures stays indirect**: no real truth, and the twin refuses such a run.
   A real hold-out (a measured artefact, or the twin accepting the run) would settle it.
4. **In `etendue calibrate`** the pass cannot make calibration-rs's lens-domain and fold checks
   (private to its run); it makes its quality and lens-model checks.
5. For new targets calibration-rs's first answer stands: rings of at most 18–20 px outer radius in
   the image on these lenses.

## Part 2: wired into `etendue calibrate`

**What the public API allows.** calibration-rs 1.5.0 exports the second pass's detection,
`dataset_runner::detection_detail_through(spec, base_dir, camera, image, detection, lens)`, which
detects one image of a manifest through a camera with the run's own lens model, scale priors and
merge. It does not export the run's orchestration nor its per-camera lens checks
(`second_pass_lenses`: `CameraLens`, the domain and fold scans are crate-private). etendue's
procedures are not calibration-rs's dataset run, so routing `etendue calibrate` through
`DatasetRun` would drop them. The route taken:
- the procedure runs on the plain detections (`features.json`);
- each calibrated camera's images are detected again through the lens it gave, by
  `detection_detail_through` on a one-image manifest with the dataset's target and the detector
  settings `etendue detect` used (now recorded in `features.json` as `detector_settings`), in the
  detectors' pixel convention; the markers are labelled and checked against the truth as
  `etendue detect` does;
- the procedure runs again on those detections with the same options; that is the result, and the
  report's `first_pass` records the first (calibration-rs's `FirstPass` record, as `real calibrate`
  prints it).
- As calibration-rs's run: a camera whose first calibration fails a quality check
  (`QualityFailed`, from the first calibration's own `assess`) or from which calibration-rs builds
  no lens model (`Invalid`) keeps its plain detections; a second calibration that fails leaves the
  first as the result, with the error recorded. Not made: the domain and fold checks (condition 4).
  Nothing of the detector's correction is etendue's.

**Interface.**
- `etendue calibrate --distortion-aware` (with `--features`), recorded in the kept run's
  `config.json` (`options.distortionAware`).
- A procedure's `"distortion_aware": true` (beside its stages; recorded with the procedure by
  value). On analytic observations a procedure's pass does not apply (logged); the flag is refused
  there, and on a target that is not a ring grid, and on a `features.json` written before the
  detector settings were recorded.
- The studio: the calibrate panel exposes no detector options, so no toggle was added; a library
  procedure with `distortion_aware` runs the pass from the studio's calibrate panel.
- **Default: off**, for `etendue calibrate` and every built-in procedure, by the evidence: it costs
  about five times the run, calibration-rs keeps it opt-in, and no gate's numbers move.

**Verification on P29 step 4's set-ups.** The seed-0 renders kept from step 4 (each arm and rig),
detected again with photometric centres (the detections are the same as step 4's, feature for
feature), then `etendue calibrate --cover-model auto` with the three-camera station's procedure
(`rig3_e2h`: one rig hand-eye stage, intrinsics and rig refined) on both rigs, plain and
`--distortion-aware`. Model error: the calibrated model's projection of each observed
point minus its true pixel, every estimated parameter included.

| rig, arm | points (plain → aware) | model error, mean 2-D (px) | model error, RMS per axis (px) | step 4's runner, aware: points, mean 2-D, RMS |
|---|---|---|---|---|
| three-camera, A | 1683 → 1779 | 0.0597 → 0.0149 | 0.0653 → 0.0175 | 1779, 0.0149, 0.0175 |
| three-camera, B90 | 1689 → 1783 | 0.0609 → 0.0175 | 0.0656 → 0.0200 | 1783, 0.0176, 0.0203 |
| three-camera, B90d | 1702 → 1785 | 0.0615 → 0.0162 | 0.0668 → 0.0178 | 1785, 0.0162, 0.0178 |
| three-camera, C90 | 1692 → 1792 | 0.0611 → 0.0168 | 0.0662 → 0.0183 | 1792, 0.0168, 0.0183 |
| six-camera, A | 3626 → 3720 | 0.1041 → 0.0706 | 0.0889 → 0.0605 | 3694, 0.0703, 0.0605 |
| six-camera, B90 | 3495 → 3641 | 0.1024 → 0.0685 | 0.0897 → 0.0599 | 3637, 0.0666, 0.0599 |
| six-camera, B90d | 3638 → 3747 | 0.1062 → 0.0719 | 0.0899 → 0.0612 | 3754, 0.0716, 0.0616 |
| six-camera, C90 | 3714 → 3742 | 0.1030 → 0.0644 | 0.0909 → 0.0562 | 3751, 0.0640, 0.0552 |

- The three-camera rows reproduce calibration-rs's own run to 3 × 10⁻⁴ px; the six-camera rows to
  0.002 px (mean 2-D) and 0.001 px (RMS per axis). Step 4 gave both seeds' ranges (0.015–0.017
  and 0.065–0.072 px); only seed 0's images were kept, so seed 0 is compared, row for row.
- The six-camera second detection keeps between 9 fewer and 26 more points than the runner's: its
  first lens is etendue's procedure's, not the runner's configuration, and the mapped detection's
  merge of its scale priors depends on the lens.
- Time: the pass took 100–158 s on 24 three-camera images (the plain calibration 1–2 s, detection
  apart) and 484–558 s on 36 six-camera images, on a machine shared with the real runs.
- **The six-camera station's own procedure** (`rig6_laser_e2h`: rig, hand-eye and laser planes
  in one stage, its stripes as `etendue detect` found them), on arm A, plain → aware: laser-plane
  distance error median 0.056 → 0.029 mm (worst 0.066 → 0.041), plane normal median 0.013 → 0.011°
  (worst 0.017 → 0.022°), triangulated points' RMS 0.020–0.036 → 0.008–0.027 mm, hand-eye
  translation 0.136 → 0.081 mm and rotation 0.011 → 0.013°, relative focal-length error
  6.0–6.9 × 10⁻⁴ → 2.8–4.0 × 10⁻⁴. 9 s → 399 s. The rotation is again the one figure that does not
  improve (condition 1).

**Gates.** The default is off and every existing output is unchanged (the new fields are absent
when off; `features.json` gains `detector_settings`), so no gate was re-run for this change.

## When and where

- **Measured** 2026-12-20 on branch `p29/distortion-aware` from `1ff1616` (main, P29 step 4);
  the code measured is commit `3c3e011` (the PR's first).
- **Tools**: calibration-rs 1.5.0; Apple M4 Pro. The real runs' wall times share the machine with
  the verification runs (six-camera) or ran alone (three-camera).
- **Commands** (local scripts, git-ignored; private paths left out):

```bash
etendue real calibrate <id> --config <cfg> [--device-spec <spec>] -o <run>            # plain
etendue real calibrate <id> --config <cfg + [detector.ringgrid.distortion_aware]> … -o <run>   # aware
etendue detect <ds> --ringgrid-centers photometric
etendue calibrate <ds> --features <ds>/features.json --procedure rig3_e2h.json --cover-model auto [--distortion-aware] -o <report>
```

- **Data**: private datasets enter only as the aggregates above.
