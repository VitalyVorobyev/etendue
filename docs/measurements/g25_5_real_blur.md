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
- **Two readings where the gate's wording allows two** (the owner decides, this record does not):
  - per-feature RMS against 0.15 px and against 0.2 px;
  - map correlation as the least and the median over the views, and pooled over them;
  - the replay at the corrected and at the recorded robot poses;
  - the plane of best focus with the tilt azimuth free and at the calibrated tilt.
- **Datasets:**
  - the six-camera tilted rig (eye-in-hand, lenses tilted about 20°): its plain ring-grid dataset
    (19 views) and its coded ring-grid dataset (20 views), the same cameras;
  - the three-camera rig (8 views), in focus;
  - `kuka_1` (30 views, a chessboard detected with `detector.measure_blur`), in focus.

  The private rigs are given as aggregate and per-camera numbers only.
- Measured 2026-12-13 on branch `p25b/real-blur` on calibration-rs 1.2.0, before the branch was
  rebased onto calibration-rs 1.3.0 (`f455a0d`). The fits and comparisons are at the code of
  `1e2e533`. The first replays (plain, sharp, in-focus rigs) were rendered with that of `3d48bf5`,
  the coded replay with that of `6e09cf4` (the cell's margin). On the `real` and render paths the
  first rebase added only main's closure reporting to the replay, the second only changed the
  board drawing's calib-targets (0.16.1 then, the 0.18.0 facade now). With 1.3.0 a kept 1.2.0 run must be calibrated again before `real replay` reads it, so
  repeating this record starts from new real runs. The re-rendered arms are at `1e2e533`'s render
  path; after a GPU out-of-memory interruption (another
  job on the machine) they were resumed by a scratch build that skips the images already rendered.
  The closed-loop arm the review suggested (the replay's own ratio and floor fed back) was not
  rendered: each arm took 1.5–3 h on the shared machine. Renders: Blender 5.2.2 (Cycles, Metal,
  Apple M4 Pro, a machine shared with other renders), adaptive sampling off, 256 samples (64 in
  the cover and recorded-pose arms), 4× supersampling when blurred.

## Summary

The six-camera rig's plain dataset was replayed in four arms, the coded dataset in one:
- **first render:** the fitted cell (fitted before the cover and blur shifts were seen; k within
  0.011 of the current fit), no cover, the cell's specular interface, corrected robot poses, 256
  samples;
- **no specular:** the current fit's cell without the specular interface (and without a cover);
- **cover:** the current fit's cell with the calibration's cover (1.5 mm, n 1.5, clear), 64 samples
  at 4× supersampling (1 024 per output pixel);
- **recorded poses:** the first render's cell at the recorded robot poses, 64 samples (the
  replay's board 13–14 px from the real one).

The cover arm is the best justified (it renders what the calibration says is there); every arm
fails.

| Criterion (threshold) | Plain: first render | Plain: no specular | Plain: cover | Plain: recorded poses | Coded |
|---|---|---|---|---|---|
| Median σ (±5 %) | −1.0 to −4.7 % on 5 cameras, −11.8 % on one: **FAIL** | −2.5 to −4.2 % on 4, −7.1 and −11.9 %: **FAIL** | −2.9 to −4.7 % on 4, −10.5 and −11.4 %: **FAIL** | −4.4 to +3.4 % on 5, −10.5 %: **FAIL** | −2.1 to +3.7 %: pass |
| Per-feature RMS, ≤ 0.2 px | 0.106–0.189: pass | 0.103–0.197: pass | 0.110–0.181: pass | **FAIL** on 3 (0.203, 0.208, 0.283) | 0.208–0.271: **FAIL** |
| Per-feature RMS, ≤ 0.15 px | **FAIL** on 4 of 6 (0.154, 0.155, 0.177, 0.189) | **FAIL** on 3 (0.156, 0.176, 0.197) | **FAIL** on 3 (0.154, 0.170, 0.181) | **FAIL** on 5 | **FAIL** on 6 |
| Plane, azimuth free (2°) | not tested (0.0° by construction) | same | same | same | same |
| Plane, calibrated tilt (2°) | **FAIL**: 3.3–13.3° | same fit | same fit | same fit | **FAIL**: 2.8–12.4° |
| Replay's free plane against the real one | 0.0–0.1° | 0.0–0.2° | 0.0–0.1° | 0.0–0.1° | 0.0–0.1° |
| Detection count (±10 %) | −2.7 % on 1; −10.7 to −90 % on 5: **FAIL** | −5.3 and −9.3 % on 2, −29 to −80 % on 4: **FAIL** | −13 to −91 %: **FAIL** | −5.3 % on 1; −10.4 to −90 % on 5: **FAIL** | −1.0 to −4.9 %: pass |
| Map r, least per view (≥ 0.9) | 0 on every camera: **FAIL** | 0: **FAIL** | 0: **FAIL** | 0: **FAIL** | 0.52–0.69: **FAIL** |
| Map r, median per view | 0.903, 0.912 on 2; 0–0.84 on 4: **FAIL** | 0.916 on 1; 0–0.89 on 5: **FAIL** | 0–0.885: **FAIL** | 0–0.877: **FAIL** | 0.81–0.86: **FAIL** |
| Map r, pooled | 0.26–0.88: **FAIL** | 0.36–0.85: **FAIL** | 0.25–0.81: **FAIL** | 0.25–0.82: **FAIL** | 0.83–0.85: **FAIL** |

Views each camera anchors (of 19) are under *Views that anchor no grid*: the plain board loses
views in every blurred arm, and the cover arm loses the most.

The blur is reproduced where views are kept: at the corrected poses per-feature σ RMS 0.10–0.20 px
with a mean of −0.01 to −0.05 px (the model under-predicts there), and the replay's free plane
within 0.2° of the real one. Because of the lost views the replay's calibration fails in every plain arm ("camera 0 has
insufficient views"); the comparison reads each replay against its own truth, which needs no
calibration. The coded replay keeps every view and calibrates (reprojection RMS 0.027 px; hand-eye
0.018°, 0.081 mm against the truth); its per-feature scatter is above 0.2 px because the real coded
fit leaves 0.21–0.27 px RMS while the detector's own scatter on the replay's images is
0.085–0.094 px, and its maps share the counts (count r 0.97–0.99) but not all the points.

The in-focus rigs test the floor only:
- three-camera rig: median σ +5.1 / +5.5 / +6.2 %: **FAIL** on all three cameras; counts +0.8 to
  +1.3 % (pass); map correlation pooled 0.82–0.91 (**FAIL** on 2 of 3), per view least 0.33–0.82,
  median 0.84–0.88 (**FAIL** on all three); per-feature RMS 0.072–0.081 px (pass);
- `kuka_1`: median σ +2.5 %, the same 14 280 detections (every point found in both, no map to
  correlate), per-feature RMS 0.079 px: pass.

The detector ratio differs between the patterns. Under shared optics (one m_p, focus, azimuth and
floor per camera over both datasets, a ratio per dataset) the coded k is higher by +0.027 to +0.133
per camera, 1.9 to 5.8 view-clustered standard errors. At equal σ (1–2.5 px) cameras 1–3 need the
same k on both patterns; camera 0 differs only at 1–1.5 px; cameras 4 and 5 differ in every band.
So on cameras 0–3 the difference is the σ range each pattern covers, and on cameras 4 and 5 it is
not explained.

Open questions:
- **(a) The 14 px twin offset.** With the recorded robot poses a detection lies 13.1–14.0 px from
  its point's projection (plain). The calibration's corrected poses bring that to 1.50–1.84 px;
  adding the 1.5 mm cover it states (index 1.5), through which each point is now projected, to
  0.07–0.41 px; adding its estimated blur shifts too, to 0.067–0.097 px (the shifts without the
  cover: 1.27–1.56 px). `features.rs` ignored the last two until this
  review. `real replay --robot-poses corrected` uses the poses, and the fitted cell now carries the
  cover so the replay renders it.
- **(b) The views that anchor no grid.** See *Views that anchor no grid*. Not specular light, not
  the cover, not the dots' contrast. In the views only the replay loses, its dots appear 13–16 %
  wider than the real ones (more blurred), and at equal dot contrast or width the real images
  still anchor far more often. Both the replay's blur at the origin and the detector's decision
  differ; neither is shown to be the whole cause. Nothing is filed upstream.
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
# the replays: the fitted cell (the coded one with blur.margin_px = 64)
etendue real replay runs/<rig> --cell blur/<rig>/cell.json --robot-poses corrected -o replay/<rig>_blur
etendue real replay runs/<rig> --cell blur/<rig>/cell.json --robot-poses recorded -o replay/<rig>_blur_recorded
etendue real replay runs/<rig> --cell <bare cell> --robot-poses corrected -o replay/<rig>_sharp
# the arms: the same cell with the cover the calibration states (written by real blur), and
# without the specular interface (the cell's surface edited)
# the comparison, read against each replay's truth (written into a replay's report too)
etendue real blur runs/<rig> --cell <bare cell> -o cmp/<rig> --replay replay/<rig>_blur
# one ratio per camera across the two patterns (test-only harness, prints)
ETENDUE_BLUR_RUNS=runs/<plain>,runs/<coded> ETENDUE_BLUR_CELL=<bare cell> \
  ETENDUE_BLUR_REPLAYS=replay/<plain>_blur,replay/<coded>_blur \
  cargo test --release -p etendue-cli pattern_dependence -- --ignored --nocapture
```

The image analyses of the lost views (glare, the origin dots, the rings around them, the light)
were scratch scripts on the kept outputs, not committed.

## The fit

The fit uses every feature's `PointBlur` (σ = √(tr Σ/2), the pixel included) and the calibration's
geometry: the views at the corrected robot poses, each point seen through the stated cover (its
defocus that of the pattern's image through the slab, lifted by t(1 − 1/n) along the line of
sight, first order off the axis), each detection compared with its projection plus the estimated
blur shift. Per camera it fits:
- the pupil magnification `m_p`;
- the focus distance from the image plane;
- the azimuth of the physical sensor tilt about the axis, beyond the calibrated tilt's direction;
- the detector ratio `k` at f/4;
- the floor σ.

The loss is soft-L1 with a 0.2 px scale. Two standard errors are given:
- **Gauss–Newton**, `s²(JᵀJ)⁻¹` on the inliers: it takes the features as independent, and has no
  sandwich correction for the robust loss;
- **view-clustered**, a jackknife over the views (each view left out, the fit restarted from the
  full one): it allows for what a view's features share (pose, light, the detector's state). It is
  0.8–6× the Gauss–Newton error here: about 2× on the plain k (1.0–1.7× on the coded), 2–6× on the
  floor, consistent with the even/odd halves.

The clustered errors still assume the views independent and the model right; they do not cover
the model's own error (the band residuals below). Every search converged on every camera.

**What the parameters mean.** m_p and the azimuth are effective: together with the focus they place
the plane of best focus, whatever the lens's real pupils and tilt. k and the f-number enter only as
the product k·A, so they are exactly degenerate; the f-number is stated (f/4) and k fitted. Within
a fit k trades against m_p: their correlation is −0.73 to −0.88 per camera (focus–m_p −0.53 to
−0.89).

### Six-camera rig, plain (σ 0.63–2.5 px)

Errors are Gauss–Newton / view-clustered.

| Camera | Features | σ median (px) | m_p | Focus (mm) | k at f/4 | Floor (px) | Azimuth (°) | RMS (px) | Explained | At the calibrated tilt: RMS, explained | Renders f/ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 3558 | 1.125 | 2.26 ± 0.007 / 0.017 | 140.4 ± 0.1 / 0.2 | 1.401 ± 0.005 / 0.010 | 0.617 ± 0.003 / 0.013 | 5.47 ± 0.04 / 0.07 | 0.120 | 0.94 | 0.254, 0.73 | 3.25 |
| cam1 | 4305 | 1.210 | 2.39 ± 0.008 / 0.015 | 140.5 ± 0.1 / 0.2 | 1.422 ± 0.006 / 0.013 | 0.600 ± 0.005 / 0.020 | −3.48 ± 0.05 / 0.06 | 0.171 | 0.90 | 0.232, 0.81 | 3.20 |
| cam2 | 4867 | 1.230 | 2.51 ± 0.006 / 0.005 | 142.8 ± 0.1 / 0.1 | 1.419 ± 0.004 / 0.007 | 0.619 ± 0.004 / 0.022 | 8.26 ± 0.04 / 0.05 | 0.137 | 0.94 | 0.371, 0.58 | 3.21 |
| cam3 | 5274 | 1.248 | 2.14 ± 0.005 / 0.009 | 138.2 ± 0.1 / 0.1 | 1.418 ± 0.004 / 0.009 | 0.664 ± 0.004 / 0.020 | 3.55 ± 0.04 / 0.05 | 0.160 | 0.92 | 0.217, 0.85 | 3.21 |
| cam4 | 4545 | 1.181 | 2.74 ± 0.012 / 0.023 | 137.6 ± 0.1 / 0.2 | 1.253 ± 0.006 / 0.019 | 0.714 ± 0.005 / 0.018 | −3.35 ± 0.06 / 0.13 | 0.203 | 0.85 | 0.248, 0.78 | 3.63 |
| cam5 | 3722 | 1.146 | 2.63 ± 0.016 / 0.031 | 136.1 ± 0.2 / 0.4 | 1.262 ± 0.009 / 0.018 | 0.672 ± 0.006 / 0.014 | −13.73 ± 0.07 / 0.13 | 0.209 | 0.82 | 0.428, 0.27 | 3.61 |

- **Against the fit before the cover and the blur shifts** (the first version of this record): m_p
  within 0.02, focus +0.0 to +0.4 mm, k within 0.011, floor within 0.001 px, azimuth within 0.01°,
  RMS unchanged.
- **Halves:** the even and the odd views agree to 0.042 in k (camera 3; at most 2.3 clustered
  errors of the difference) and 0.33° in azimuth.
- **The tilt azimuth:** the calibrated tilt's direction leaves 0.22–0.43 px RMS, and turning it by
  3–14° brings that to 0.12–0.21 px. Where the turn comes from is not settled.
- **The robot-pose corrections:** median 0.31° and 1.77 mm, largest 0.67° and 3.91 mm. The export's
  per-view poses equal the corrected chain to 8e-16°.

**One k per camera across σ** (the residual σ_model − σ_measured in bands of the fit's σ: negative
where the model under-predicts):

| Camera | k a band alone needs, in bands σ < 1 / 1–1.5 / 1.5–2 / 2–2.5 / 2.5–3 px | Mean residual per band (px) |
|---|---|---|
| cam0 | 1.33 / 1.37 / 1.42 / 1.40 / 1.42 | −0.009 … +0.021 |
| cam1 | 1.37 / 1.47 / 1.42 / 1.40 / 1.41 | −0.026 … +0.043 |
| cam2 | 1.37 / 1.42 / 1.43 / 1.41 / 1.43 | −0.004 … +0.025 |
| cam3 | 1.38 / 1.42 / 1.43 / 1.42 / 1.42 | −0.011 … +0.025 (+0.20 in 34 features at 3–4 px) |
| cam4 | 1.21 / 1.23 / 1.26 / 1.29 / 1.24 | −0.016 … +0.069 |
| cam5 | 1.20 / 1.24 / 1.27 / 1.26 / 1.30 | −0.044 … +0.000 |

Over the plain run's σ range one k holds per camera within band residuals of ±0.05 px (+0.07 px on
camera 4). The band below 1 px needs a k 3–5 % lower; there the floor dominates and k is
weakly determined.

### Six-camera rig, coded (σ 0.7–6 px)

| Camera | Features | σ median (px) | m_p | Focus (mm) | k at f/4 | Floor (px) | Azimuth (°) | RMS (px) | Explained | At the calibrated tilt: RMS, explained | Renders f/ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 2609 | 1.956 | 2.19 ± 0.008 / 0.011 | 143.1 ± 0.1 / 0.1 | 1.500 ± 0.006 / 0.005 | 0.679 ± 0.008 / 0.012 | 5.2 ± 0.07 / 0.06 | 0.210 | 0.97 | 0.341, 0.91 | 3.06 |
| cam1 | 2554 | 2.052 | 2.38 ± 0.012 / 0.020 | 143.0 ± 0.1 / 0.2 | 1.476 ± 0.007 / 0.007 | 0.621 ± 0.012 / 0.021 | −3.3 ± 0.09 / 0.10 | 0.267 | 0.95 | 0.318, 0.93 | 3.11 |
| cam2 | 2508 | 2.023 | 2.47 ± 0.009 / 0.016 | 144.1 ± 0.1 / 0.2 | 1.482 ± 0.005 / 0.008 | 0.640 ± 0.009 / 0.016 | 7.9 ± 0.06 / 0.09 | 0.217 | 0.97 | 0.480, 0.85 | 3.10 |
| cam3 | 2526 | 1.920 | 2.12 ± 0.008 / 0.014 | 139.3 ± 0.1 / 0.2 | 1.462 ± 0.006 / 0.009 | 0.666 ± 0.008 / 0.018 | 3.7 ± 0.07 / 0.06 | 0.216 | 0.96 | 0.281, 0.94 | 3.14 |
| cam4 | 2403 | 1.908 | 2.63 ± 0.011 / 0.011 | 138.4 ± 0.1 / 0.2 | 1.438 ± 0.006 / 0.008 | 0.709 ± 0.008 / 0.016 | −2.8 ± 0.07 / 0.09 | 0.258 | 0.95 | 0.299, 0.93 | 3.19 |
| cam5 | 2354 | 1.928 | 2.42 ± 0.012 / 0.009 | 137.8 ± 0.1 / 0.1 | 1.460 ± 0.007 / 0.008 | 0.707 ± 0.010 / 0.017 | −12.9 ± 0.09 / 0.10 | 0.272 | 0.95 | 0.684, 0.66 | 3.14 |

- **Shared with the plain fit:** the same cameras give the same azimuths within 0.9°, focus within
  2.7 mm and m_p within 0.21.
- **The bands** (σ_model − σ_measured): below 1 px the model under-predicts by 0.034–0.063 px (the
  band alone needs k 1.53–1.75); at 1–2.5 px it over-predicts by +0.001 to +0.105 px (k
  1.35–1.49); at 2.5–4 px the residual is within ±0.04 px; above 4 px it under-predicts by
  0.13–0.30 px (k 1.50–1.59).

### The plane of best focus

- **Azimuth free:** the lens model's plane and the plane fitted free of any lens model agree to
  0.0° on every camera. This is by construction: with the azimuth free the lens model spans the same
  three-parameter family of planes as the free fit. The real side of the 2° criterion is **not
  tested** in this reading.
- **At the calibrated tilt** (`--fixed-tilt`): the lens model's plane lies 3.3, 3.4, 8.0, 3.4, 3.3
  and 13.3° from the free plane (plain), 5.1, 3.2, 7.7, 3.6, 2.8 and 12.4° (coded): **FAIL** of the
  2° criterion on every camera. The RMS rises to 0.22–0.43 px (plain) and 0.28–0.68 px (coded); on
  camera 5 the plain fit explains 0.27 of the variance and its defocus is not determined.
- **Between runs:** the replay's free plane lies 0.0–0.1° from the real one wherever both determine
  it. That checks the render, not the lens model.

### One k per camera across the two patterns

Each dataset is fitted alone and then both under shared optics: one m_p, focus, azimuth and floor
per camera over both datasets' features, with a k per dataset or one k for both. Each run keeps its
own calibration (poses, cover, blur shifts). The errors of the shared fit are view-clustered (a
jackknife over the views of both runs).

| Camera | k plain alone | k coded alone | Shared optics: k plain, k coded | Δk (clustered) | One k: RMS cost | Band 1–1.5 / 1.5–2 / 2–2.5 px, plain vs coded |
|---|---|---|---|---|---|---|
| cam0 | 1.401 ± 0.010 | 1.500 ± 0.005 | 1.431 ± 0.014, 1.496 ± 0.020 | +0.065 ± 0.017 (3.8) | +2.8 % | 1.40 / 1.45 / 1.44 vs 1.47 / 1.46 / 1.49 |
| cam1 | 1.422 ± 0.013 | 1.476 ± 0.007 | 1.430 ± 0.018, 1.466 ± 0.020 | +0.036 ± 0.018 (2.0) | +1.1 % | 1.48 / 1.43 / 1.41 vs 1.44 / 1.45 / 1.47 |
| cam2 | 1.419 ± 0.007 | 1.482 ± 0.008 | 1.424 ± 0.009, 1.465 ± 0.010 | +0.041 ± 0.011 (3.6) | +1.8 % | 1.42 / 1.44 / 1.42 vs 1.42 / 1.43 / 1.46 |
| cam3 | 1.418 ± 0.009 | 1.462 ± 0.009 | 1.422 ± 0.010, 1.449 ± 0.013 | +0.027 ± 0.014 (1.9) | +0.8 % | 1.42 / 1.44 / 1.42 vs 1.41 / 1.42 / 1.42 |
| cam4 | 1.253 ± 0.019 | 1.438 ± 0.008 | 1.280 ± 0.018, 1.412 ± 0.011 | +0.133 ± 0.023 (5.8) | +5.5 % | 1.26 / 1.29 / 1.32 vs 1.33 / 1.33 / 1.38 |
| cam5 | 1.262 ± 0.018 | 1.460 ± 0.008 | 1.323 ± 0.016, 1.431 ± 0.019 | +0.108 ± 0.027 (4.0) | +2.8 % | 1.30 / 1.33 / 1.34 vs 1.37 / 1.39 / 1.43 |

(The alone errors are the view-clustered ones; the cost is the RMS over both datasets' features,
one k against a k per dataset.)

- **Under shared optics the difference shrinks** from +0.04…+0.20 (each alone) to +0.03…+0.13: part
  of the difference alone was the optics each dataset chose. Across the cameras, the alone Δk
  follows the alone Δm_p (coded − plain, −0.01 to −0.20) with r = −0.93: k trades against m_p.
- **At equal σ** (1–2.5 px, where both patterns have features) cameras 1–3 need the same k on both
  patterns within the band scatter; camera 0 differs at 1–1.5 px only; cameras 4 and 5 need
  0.04–0.10 more on the coded board in every band. On cameras 0–3 the pattern difference comes from
  the bands only one pattern has (below 1 px and above 2.5 px, where the coded residuals are
  largest), so it is confounded with the σ range. On cameras 4 and 5 it is not, and it is not
  explained: their plain k is 0.15 below the other cameras', their coded k is not.
- **The detector on known blur.** The replays render the fitted model exactly; their own fits
  measure the detector. The plain replay holds one k per camera at 0.034–0.041 px RMS, band
  residuals within ±0.04 px up to 2.5 px. The coded replay leaves the detector's own trend over σ at
  0.085–0.094 px RMS: σ_model − σ_measured −0.05 px below 1 px, +0.05 to +0.09 px at 1–2 px, −0.02
  to −0.09 px above 3 px (the model under-predicts the replay's own σ there). The real coded run has
  the same shape at 1–4 px. Above 4 px the real run under-predicts by 0.13–0.30 px against
  0.04–0.09 px for the detector on the model's images: most of that excess is not the detector's
  estimator, but the optics model or the real PSF at large defocus (or truncation: only the
  features found are fitted).
- **The ratio the replays' detector has on its renders:** 1.106–1.122 on the plain board,
  1.211–1.221 on the coded board, over each run's σ range, against the 1.138 and 1.147 the cells
  assumed (G25.3, untilted). That is a coded / plain ratio of 1.09–1.10 from the detector alone,
  against 1.03–1.07 (cameras 0–3) and 1.15–1.16 (cameras 4 and 5) on the real runs alone.
- **Where the limitation lies:** one k per camera does not hold across the patterns on cameras 4
  and 5; on the others the difference is the σ range. G25.3 stays FAIL and open.

### The in-focus rigs: the floor only

- **The three-camera rig** (σ 0.48–0.82 px): the defocus is not determined (explained 0.01–0.09).
  The cell gets the floor alone. The detections lie 0.06–0.09 px from their projections with the
  corrected robot poses, 0.37–0.38 px with the recorded ones.
- **`kuka_1`** (14 035 features, σ median 0.70 px): not determined (explained 0.31, clustered
  errors over half the value). The corrections are 0.06° and 0.62 mm median. The geometry check is
  0.13 px with the corrected poses, 1.98 px with the recorded ones.

## The replays against the real runs

σ is per camera, real / replay. The residual RMS is the real calibration's reprojection residual
against the replay's detection error against its truth. Map r is the correlation of the detection
maps over the points the real calibration projects inside each image: per view (least and median
over the views where it is defined: a view one side detects nothing in and the other something
counts as 0) and pooled over the views. Count r is the correlation of the per-view counts.

### Six-camera rig, plain, blurred (the first render: no cover, corrected poses)

The replay rendered the cell fitted before the cover and the blur shifts (its values within 0.011
in k of the table above); the comparison is against the current fit.

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r: least / median / pooled | Count r | Views lost | k at f/4, real / replay | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.125 / 1.096 | −2.6 % | 328 | 0.106 | −0.019 | 3558 / 351 | −90.1 % | 0 / 0 / 0.255 | 0.237 | 11 | 1.401 / — (one view) | — | 0.133 / 0.035 |
| cam1 | 1.210 / 1.067 | −11.8 % | 1470 | 0.154 | −0.040 | 4305 / 1593 | −63.0 % | 0 / 0 / 0.484 | 0.494 | 11 | 1.422 / 1.383 | 1.108 | 0.105 / 0.036 |
| cam2 | 1.230 / 1.172 | −4.7 % | 4075 | 0.130 | −0.035 | 4867 / 4346 | −10.7 % | 0 / 0.912 / 0.834 | 0.800 | 3 | 1.419 / 1.390 | 1.118 | 0.125 / 0.047 |
| cam3 | 1.248 / 1.192 | −4.4 % | 4794 | 0.155 | −0.048 | 5274 / 5134 | −2.7 % | 0 / 0.903 / 0.880 | 0.833 | 1 | 1.418 / 1.396 | 1.122 | 0.125 / 0.044 |
| cam4 | 1.181 / 1.168 | −1.0 % | 3003 | 0.177 | −0.028 | 4545 / 3401 | −25.2 % | 0 / 0.839 / 0.685 | 0.690 | 6 | 1.253 / 1.230 | 1.115 | 0.115 / 0.039 |
| cam5 | 1.146 / 1.107 | −3.5 % | 1497 | 0.189 | −0.025 | 3722 / 1710 | −54.1 % | 0 / 0 / 0.518 | 0.506 | 8 | 1.262 / 1.237 | 1.106 | 0.113 / 0.034 |

- **The replay's detector ratio on its own renders** is 1.106–1.122 (its fitted k at f/4 times its
  rendering f-number over 4), against the 1.138 the cell assumed (G25.3, untilted). The replay's σ
  lands 1–5 % under the real one in the matched features (mean −0.02 to −0.05 px): the model
  under-predicts there, consistent with that ratio.
- **Camera 1's median** is 11.8 % low, but the replay keeps only 5 of its 16 real views, so the two
  medians are over different views. On the features found in both, the mean difference is
  −0.040 px.
- **The per-view map r** is 0 in every view one side detects in and the other not, so with views
  lost its least is 0 on every camera and its median 0 on cameras 0, 1 and 5.
- **The noise law** (ten σ² bins, the variance from the median |r|²): real a 0.0001–0.0023 px², b
  0.0015–0.0031; replay a −0.0008 to −0.0005 px², b 0.0009–0.0011. The real residuals include the
  calibration's model error, the replay's are detection errors against truth: not the same
  quantity. The replay's b is 35–70 % of the real b.

### Blur on against blur off (six-camera rig, plain)

The sharp replay renders with no blur and finds far more than the real images show: 13 325, 5 121,
12 795, 12 998, 5 533 and 12 661 features, against 3 558–5 274 real (+19 % to +275 %). Its σ is
0.56 px against 1.15–1.25 real (−50 to −55 %), and its map correlation pooled 0.10–0.22 (per view
median 0–0.25). Its detection error against truth is 0.027–0.030 px; blurred it is 0.034–0.047 px
on the features each finds. The sharp replay without the specular interface (the arm below) finds
the same within 2.3 % per camera and loses the same views.

### Six-camera rig, plain, blurred, no specular interface

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r: least / median / pooled | Count r | Views lost | k at f/4, real / replay | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.125 / 1.045 | −7.1 % | 652 | 0.103 | −0.029 | 3558 / 706 | −80.2 % | 0 / 0 / 0.360 | 0.362 | 10 | 1.401 / — | — | 0.133 / 0.034 |
| cam1 | 1.210 / 1.066 | −11.9 % | 1483 | 0.156 | −0.043 | 4305 / 1604 | −62.7 % | 0 / 0 / 0.487 | 0.493 | 11 | 1.422 / — | — | 0.105 / 0.039 |
| cam2 | 1.230 / 1.178 | −4.2 % | 4121 | 0.134 | −0.034 | 4867 / 4416 | −9.3 % | 0 / 0.916 / 0.838 | 0.820 | 3 | 1.419 / 1.385 | 1.111 | 0.125 / 0.050 |
| cam3 | 1.248 / 1.207 | −3.3 % | 4618 | 0.145 | −0.030 | 5274 / 4995 | −5.3 % | 0 / 0.890 / 0.848 | 0.805 | 2 | 1.418 / 1.408 | 1.130 | 0.125 / 0.044 |
| cam4 | 1.181 / 1.151 | −2.5 % | 2860 | 0.176 | −0.027 | 4545 / 3233 | −28.9 % | 0 / 0.857 / 0.665 | 0.710 | 7 | 1.253 / 1.222 | 1.110 | 0.115 / 0.038 |
| cam5 | 1.146 / 1.109 | −3.3 % | 1522 | 0.197 | −0.033 | 3722 / 1763 | −52.6 % | 0 / 0 / 0.517 | 0.506 | 8 | 1.262 / 1.194 | 1.076 | 0.113 / 0.038 |

The current fit's cell, its surface without the specular interface (and without a cover; the replay
warns that the run's calibration models one). Paper 160–163 DN, Michelson contrast 0.35–0.38. Its
calibration fails as the first render's does.

### Six-camera rig, plain, blurred, with the cover

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r: least / median / pooled | Count r | Views lost | k at f/4, real / replay | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.125 / 1.007 | −10.5 % | 309 | 0.110 | −0.036 | 3558 / 334 | −90.6 % | 0 / 0 / 0.245 | 0.260 | 11 | 1.401 / — | — | 0.133 / 0.040 |
| cam1 | 1.210 / 1.073 | −11.4 % | 1433 | 0.154 | −0.039 | 4305 / 1535 | −64.3 % | 0 / 0 / 0.482 | 0.493 | 11 | 1.422 / 1.371 | 1.098 | 0.105 / 0.053 |
| cam2 | 1.230 / 1.181 | −4.0 % | 3768 | 0.130 | −0.021 | 4867 / 3999 | −17.8 % | 0 / 0.885 / 0.793 | 0.828 | 4 | 1.419 / 1.391 | 1.116 | 0.125 / 0.056 |
| cam3 | 1.248 / 1.190 | −4.6 % | 4266 | 0.147 | −0.037 | 5274 / 4577 | −13.2 % | 0 / 0.881 / 0.806 | 0.819 | 3 | 1.418 / 1.384 | 1.111 | 0.125 / 0.054 |
| cam4 | 1.181 / 1.147 | −2.9 % | 2408 | 0.170 | −0.028 | 4545 / 2688 | −40.9 % | 0 / 0.823 / 0.604 | 0.616 | 8 | 1.253 / 1.209 | 1.097 | 0.115 / 0.051 |
| cam5 | 1.146 / 1.093 | −4.7 % | 881 | 0.181 | −0.008 | 3722 / 1025 | −72.5 % | 0 / 0 / 0.381 | 0.371 | 10 | 1.262 / — | — | 0.113 / 0.051 |

The current fit's cell with the calibration's cover (1.5 mm, n 1.5, clear), rendered as a glass
slab at 64 samples and 4× supersampling (1 024 samples per output pixel). Paper 83–85 DN (the real
images 58–113), Michelson contrast 0.22–0.24, detection error against truth 0.040–0.056 px. The
cover makes the replay lose more, not fewer, views. Its blur depth is the slab's top face, 1 mm
nearer than the image the lens sees (note 3).

### Six-camera rig, plain, blurred, at the recorded robot poses

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r: least / median / pooled | Count r | Views lost | k at f/4, real / replay | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.125 / 1.163 | +3.4 % | 318 | 0.104 | +0.014 | 3558 / 343 | −90.4 % | 0 / 0 / 0.249 | 0.237 | 11 | 1.401 / — | — | 0.133 / 0.037 |
| cam1 | 1.210 / 1.084 | −10.5 % | 1486 | 0.203 | −0.036 | 4305 / 1648 | −61.7 % | 0 / 0 / 0.477 | 0.492 | 11 | 1.422 / 1.386 | 1.110 | 0.105 / 0.038 |
| cam2 | 1.230 / 1.176 | −4.4 % | 3974 | 0.193 | −0.028 | 4867 / 4359 | −10.4 % | 0 / 0.877 / 0.803 | 0.800 | 3 | 1.419 / 1.396 | 1.123 | 0.125 / 0.047 |
| cam3 | 1.248 / 1.200 | −3.8 % | 4512 | 0.193 | −0.034 | 5274 / 4993 | −5.3 % | 0 / 0.869 / 0.821 | 0.807 | 2 | 1.418 / 1.401 | 1.125 | 0.125 / 0.044 |
| cam4 | 1.181 / 1.175 | −0.5 % | 3387 | 0.283 | −0.020 | 4545 / 3955 | −13.0 % | 0 / 0.823 / 0.722 | 0.784 | 4 | 1.253 / 1.232 | 1.117 | 0.115 / 0.040 |
| cam5 | 1.146 / 1.105 | −3.6 % | 590 | 0.208 | +0.010 | 3722 / 708 | −81.0 % | 0 / 0 / 0.303 | 0.305 | 11 | 1.262 / — | — | 0.113 / 0.034 |

The first render's cell at the robot poses the dataset recorded, 64 samples at 4× supersampling.
The replay's board then lies 13–14 px from where the real images show it, so a board point is seen
at a slightly different pose, and the matched per-feature RMS rises (0.104–0.283 px against
0.106–0.189 at the corrected poses). It loses about as many views (60 of 114 against 58).

### Views that anchor no grid (question b)

A plain ring grid is anchored by three origin dots; an image whose dots the detector does not read
yields no features. Views each camera anchors, of 19:

| Camera | Real | Sharp | Sharp, no specular | Blurred: first render | Blurred: no specular | Blurred: cover | Blurred: recorded poses |
|---|---|---|---|---|---|---|---|
| cam0 | 12 | 19 | 19 | 1 | 2 | 1 | 1 |
| cam1 | 16 | 11 | 11 | 5 | 5 | 5 | 5 |
| cam2 | 19 | 19 | 19 | 16 | 16 | 15 | 16 |
| cam3 | 19 | 19 | 19 | 18 | 17 | 16 | 17 |
| cam4 | 17 | 11 | 11 | 11 | 10 | 9 | 13 |
| cam5 | 13 | 19 | 19 | 5 | 5 | 3 | 2 |

- **Not specular light.** The sharp replay loses the same eight views (2, 11, 13–18) on cameras 1 and
  4 with and without the specular interface; in each of them every one of the 770–1 015 rings is
  rejected with an uncorrected centre. In the blurred replay the share of glare (pixels within a
  7.5° lobe of the mirror direction) is 0.55 in the lost images against 0.59 in the kept ones:
  it does not separate them. The blurred replay without the specular interface (paper
  160 against 123–130 DN) anchors the same views within one per camera.
- **Not the dots' contrast.** The dots' darkness relative to equivalent empty sites (a z-score over
  the sites' scatter, at positions projected through the cover):
  - real: anchored images median z 19.6 (5.2–53.5), lost 7.9 (3.7–12.1);
  - blurred replay: anchored 39.0 (6.4–120), lost 7.0 (0.6–29.7);
  - in the 40 images the replay loses and the real run anchors, real z 10.8 against replay 9.5, and
    the per-pixel contrast-to-noise ratio is higher in the replay (15.3 against 12.7).

  At equal z the real images anchor far more often:

  | Dot z | Real anchored | Replay anchored |
  |---|---|---|
  | 6–10 | 15 / 29 | 1 / 18 |
  | 10–15 | 16 / 19 | 1 / 12 |
  | 15–20 | 19 / 19 | 5 / 10 |
  | 20–30 | 27 / 27 | 13 / 15 |
  | ≥ 30 | 18 / 18 | 36 / 36 |
- **The dots' apparent size differs where the replay loses.** The half-depth radius of each dot's
  radial darkness profile (the empty sites' profile subtracted; the drawn radius is 2.2–2.3 px in
  both): equal where both runs anchor (replay / real 0.98), 16 % wider in the replay in the images
  only the replay loses, 49 % wider where both lose; per camera 13–20 % wider on cameras 0, 1 and 5,
  equal (0.97–1.02) on cameras 2–4. Anchoring follows the apparent size on both sides, but not in
  the same way: at 1.2–1.5 times the drawn radius the real images anchor 28 of 34, the replay 3 of
  22. So the replay blurs the dots more than the real lens in the views it loses, the views where
  the origin is most defocused (where few detected features constrain the fit), and at equal
  apparent size the detector still anchors the real images more often. The same holds in the no-specular arm (1.16, 0.98, 1.52), the cover
  arm (1.13, 0.98, 1.30) and at the recorded poses (1.15, 0.98, 1.39).
- **The rings around the dots.** Of the 24 rings within 2.3 pitches of the dots, a lost blurred
  replay image rejects 5–10 as unanchored and 8–9 with an uncorrected centre, and 5–10 are not
  detected (camera means); a lost real image rejects 1–4 as unanchored and 6–10 with an
  uncorrected centre, and 12–16 are not detected. An anchored replay image finds about 20 of them,
  an anchored real image 8–22 (as few as 8 on camera 0, where the real run still anchors).
- **The light.** The real images are 3.3–4.1 times brighter at the bottom of every camera's image
  than at the top (paper level), whatever the camera's azimuth on the rig: a light tied to each
  camera, near its axis, not the cell's annulus. The replay's paper varies by 1.07–1.22 across the
  frame and is brighter (118–130 against 58–113 DN). The cell cannot draw a light per camera; this
  arm was not rendered.
- **Pixel noise** is the same on both sides (1.7–3.0 DN real, 1.7–3.3 DN replay).

So the photometry differs in two measured ways (the dots' blur in the lost views, the light), and
the detector's decision differs at equal dot contrast. Neither is shown to be the whole cause; no
upstream report is filed until one is.


### Six-camera rig, coded, blurred (no cover, corrected poses)

| Camera | σ median (px) | Change | Matched | Per-feature RMS (px) | Mean (px) | Detected | Change | Map r: least / median / pooled | Count r | Views lost | k at f/4, real / replay | Replay's k on its renders | Residual RMS (px) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| cam0 | 1.956 / 1.919 | −1.9 % | 2379 | 0.208 | +0.050 | 2609 / 2481 | −4.9 % | 0.66 / 0.84 / 0.840 | 0.986 | 0 | 1.500 / 1.595 | 1.220 | 0.173 / 0.103 |
| cam1 | 2.052 / 2.019 | −1.6 % | 2364 | 0.271 | +0.055 | 2554 / 2514 | −1.6 % | 0.65 / 0.81 / 0.828 | 0.988 | 0 | 1.476 / 1.569 | 1.221 | 0.176 / 0.119 |
| cam2 | 2.023 / 2.064 | +2.0 % | 2330 | 0.219 | +0.049 | 2508 / 2477 | −1.2 % | 0.57 / 0.82 / 0.831 | 0.984 | 0 | 1.482 / 1.565 | 1.213 | 0.192 / 0.117 |
| cam3 | 1.920 / 1.932 | +0.6 % | 2366 | 0.212 | +0.058 | 2526 / 2502 | −1.0 % | 0.52 / 0.83 / 0.852 | 0.977 | 0 | 1.462 / 1.549 | 1.217 | 0.170 / 0.102 |
| cam4 | 1.908 / 1.978 | +3.7 % | 2228 | 0.235 | +0.052 | 2403 / 2368 | −1.5 % | 0.69 / 0.83 / 0.849 | 0.979 | 0 | 1.438 / 1.515 | 1.211 | 0.152 / 0.113 |
| cam5 | 1.928 / 1.888 | −2.1 % | 2190 | 0.261 | +0.037 | 2354 / 2314 | −1.7 % | 0.64 / 0.86 / 0.854 | 0.972 | 0 | 1.460 / 1.547 | 1.217 | 0.142 / 0.107 |

- **The ratio on the replay's images:** 1.211–1.221, against the 1.147 the cell assumed (G25.3,
  untilted). The replay's matched σ is 0.04–0.06 px above the real σ (the model over-predicts in
  the matched features), while the medians agree within ±4 %.
- **Contrast and detection error:** the replay's Michelson contrast is 0.35–0.37, and its detection
  error against truth is 0.10–0.12 px (σ up to 6 px).
- **The noise law** (b): real 0.0009–0.0018, replay 0.0011–0.0014.


### The in-focus rigs

| Rig, camera | σ median (px) | Change | Per-feature RMS (px) | Detected | Change | Map r: least / median / pooled | Count r |
|---|---|---|---|---|---|---|---|
| three-camera, cam0 | 0.557 / 0.588 | +5.5 % | 0.074 | 453 / 457 | +0.9 % | 0.72 / 0.88 / 0.87 | 0.998 |
| three-camera, cam1 | 0.537 / 0.565 | +5.1 % | 0.072 | 389 / 394 | +1.3 % | 0.33 / 0.84 / 0.82 | 0.995 |
| three-camera, cam2 | 0.625 / 0.664 | +6.2 % | 0.081 | 399 / 402 | +0.8 % | 0.82 / 0.88 / 0.91 | 0.989 |
| `kuka_1` | 0.702 / 0.720 | +2.5 % | 0.079 | 14 280 / 14 280 | 0.0 % | — (every point found in both) | — |

The floor-only cells reproduce the counts. The three-camera rig's σ lands 5–6 % high: the sharp
replay shows that the detector's own minimum on a rendered image is about 0.56 px (σ 0.562–0.567 px
with no blur), the same size as this rig's measured σ (0.54–0.63 px). The fitted floor already holds
the real detector's minimum, and the replay's detector adds its own, so the floor is counted twice.

## Notes

1. **Prior art.** These fits reproduce the P25 blur study's (a separate worktree, now superseded):
   the per-camera azimuth turn, k ≈ 1.4 at f/4 and the floor ≈ 0.6–0.7 px on the six-camera rig.
2. **A coded replay refused after rendering.** The first blurred replay of the coded dataset rendered
   for 1 h 47 min and was then refused: its blur reached 34 px past the 32 px margin, through the
   depth pass beyond the target. A cell's `blur.margin_px` now raises the margin, and the check
   before Blender runs now bounds everything behind the targets at infinity: the same cell is now
   refused before rendering, at 34.0 px.
3. **The cover in a blurred replay.** The cell carries the calibration's cover, rendered as a glass
   slab. The blur's depth comes from the render's depth pass, which stops at the slab's top face,
   1.5 mm above the board, while the image the lens focuses lies 0.5 mm above it: the covered
   replay's blur is computed for a surface 1 mm nearer, about 9 % of its defocus term at this rig's
   focus.
4. **Noise law.** Its intercept is a straight line's through binned variances, not a variance; the
   replay's is negative (−0.0008 to −0.0005 px²) because its detection error against truth grows
   faster than linearly in σ².
