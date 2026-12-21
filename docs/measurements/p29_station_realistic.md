# P29 step 4: the station's illumination set-ups judged on the realistic render

> **Re-judged, 2026-12-21** ([p29_white_cell_rejudged.md](p29_white_cell_rejudged.md)). The
> ranking below is of the reprojection and the centre error. It is not a ranking of the
> calibrations: their model error against the truth is the same in every arm here, and it stayed
> the same when the white cell was varied (where the LEDs sit, the kit's colour, the floor) and
> rebuilt with the machine and a 150 mm service keep-out. The white cell is not rejected on
> accuracy; it loses to the soft table on centre error, power and the walls' reflectance.

**In short.**
- **The owner's figure passes everywhere.** The final mean reprojection error is below 0.1 px for
  every arm of both rigs: three-camera 0.017–0.021 px, six-camera 0.056–0.078 px.
- **The figure does not show how far the calibration is from the camera.** Measured against the
  truth, the calibrated model is off by 0.065–0.067 px per axis (three-camera) and 0.090–0.092 px
  per axis (six-camera), in every arm. As a mean 2-D length that is 0.06 px and 0.10–0.11 px.
  - The cause is a bias in calibration-rs's photometric ring centre that grows with the lens
    distortion. The calibration absorbs it into its parameters, so it never shows in the
    reprojection.
  - calibration-rs 1.5.0 already removes most of it with `detector.ringgrid.distortion_aware`:
    0.017–0.020 px per axis (three-camera) and 0.056–0.062 px (six-camera). The real runs'
    configurations do not turn it on.
- **Ranking.** The soft table (arm A) is the best arm on both rigs, on the reprojection and on the
  centre error, by more than the seed scatter. On the six-camera rig every arm differs from every
  other beyond the scatter: A 0.056 < B90d 0.066 < B90 0.073 < C90 0.078 px.
- **What limits the arms.**
  - Every arm: the distortion bias.
  - The white cell: the cover's mirror image of the bright cell, whose local error a calibration
    cannot absorb.
  - The six-camera rig: markers lost at 150–175 mm, 40 % there.
- **What was rendered.** Two full renders per arm and rig (seeds 0 and 1). No realisation is a
  sensor-only re-roll. The render's own noise is 1–8 % of the image's noise variance.

## The question

The owner's objective: a final reprojection error below **0.1 px** for the three-camera rig and
for the six-camera six-laser rig, **on a realistic render** of a stated illumination set-up, so
that illumination can be optimised on renders. Calibration is calibration-rs 1.5.0 as it is.

This record does three things:
- renders the station's illumination set-ups again with everything P29 added;
- detects and calibrates them as the station record did, over two full noise realisations;
- says which set-ups reach the objective, and what limits each.

The earlier station record ([station_design.md](station_design.md)) gave 0.031 px (three-camera)
and 0.062 px (six-camera). Its renders differed from these in four ways:
- **The sensor.**
  - Then: a template from another project, too quiet in σ by 1.8× (six-camera) and 3.4×
    (three-camera) ([p29_real_noise.md](p29_real_noise.md)).
  - Now: the measured readout of each real camera (P29 step 1d).
- **The render's own noise.**
  - Then: path tracing under the cover sampled the light badly, 15 % per pixel on white paper at
    256 samples.
  - Now: next-event light through the cover, the cover's mirror image split into its own layer,
    and supersampling 2 ([g29_1_cover_shadow.md](g29_1_cover_shadow.md)).
- **The white cell.**
  - Then: a uniform-world stand-in, because a path tracer at 256 samples gave 20× the sensor's
    noise in it ([g28_white_cell.md](g28_white_cell.md)).
  - Now: the furnished cell itself, by final gather
    ([g29_2_final_gather.md](g29_2_final_gather.md)).
- **The blur.**
  - Then: every camera blurred, but with a nominal thin lens: pupil magnification 1, no blur floor;
    the six-camera rig at f/3.1 focused at 140 mm, the three-camera rig at f/4 and 180 mm.
  - Now: each camera's lens as `etendue real blur` fitted it on the real captures (below).
  - The brief that started this step said the earlier renders had no blur. They had the nominal
    blur.

## Result

Two realisations per arm and rig, given as **mean ± scatter**. The scatter is the standard
deviation of the two seeds. Both realisations are **full renders** (seeds 0 and 1, see "Seeds"
below). Quantities are defined in "What is measured" below.

### Three-camera rig (8 poses, 24 views)

| | A, soft table | B90, white cell | B90d, cell + dark disc | C90, white kit |
|---|---|---|---|---|
| whole markers found | 96.2 % ± 0.0 | 96.8 % ± 0.3 | 96.9 % ± 0.0 | 97.1 % ± 0.5 |
| views lost | 0 of 24 | 0 | 0 | 0 |
| centre error, RMS per axis | 0.0667 ± 0.0001 px | 0.0688 ± 0.0004 | 0.0699 ± 0.0005 | 0.0696 ± 0.0008 |
| structured part / white part | 0.0648 / 0.0096 | 0.0680 / 0.0086 | 0.0690 / 0.0093 | 0.0680 / 0.0105 |
| left after the per-view affine part | 0.0143 | 0.0212 | 0.0196 | 0.0202 |
| **reprojection, mean 2-D** | **0.0165 ± 0.0003 px** | **0.0214 ± 0.0003** | **0.0207 ± 0.0003** | **0.0205 ± 0.0002** |
| reprojection, RMS per axis / RMS 2-D | 0.0137 / 0.0193 | 0.0211 / 0.0298 | 0.0195 / 0.0275 | 0.0197 / 0.0278 |
| **model error against the truth, RMS per axis** (mean 2-D) | **0.0653** (0.060) | **0.0655** (0.061) | **0.0671** (0.062) | **0.0668** (0.061) |
| the same with `distortion_aware` | 0.0174 (0.015) | 0.0201 (0.017) | 0.0181 (0.016) | 0.0184 (0.017) |
| focal length, worst camera | 7.7e-4 | 7.3e-4 | 7.9e-4 | 7.6e-4 |
| principal point, worst camera | 0.46 ± 0.08 px | 0.38 ± 0.06 | 0.36 ± 0.04 | 0.49 ± 0.10 |
| rig extrinsics, worst camera | 0.035° / 0.057 mm | 0.026° / 0.051 mm | 0.029° / 0.059 mm | 0.038° / 0.052 mm |
| hand-eye | 0.032° / 0.31 mm | 0.029° / 0.24 mm | 0.024° / 0.23 mm | 0.035° / 0.34 mm |
| white / black at the markers, DN of 255 | 105 / 20 | 160 / 73 | 107 / 26 | 129 / 55 |
| Michelson contrast, median (10th percentile of views) | 0.66 (0.37) | 0.38 (0.35) | 0.63 (0.33) | 0.39 (0.36) |
| veil, median of frames (worst view) | 10.9 (102) DN | 54.6 (62) | 4.4 (72) | 41.8 (45) |
| pixels at the top code, mean (worst image) | 0.5 % (3.7 %) | 19 % (47 %) | 20 % (47 %) | 25 % (47 %) |
| render σ / sensor σ, white (black) | 0.12 (0.00) | 0.22 (0.14) | 0.24 (0.17) | 0.17 (0.14) |
| ring edge width, median (10–90 %) | 2.9 px (2.3–3.7) | 2.6 (2.2–3.4) | 2.6 (2.3–3.5) | 2.6 (2.2–3.3) |
| wall time of one realisation | 609 s | 903 s ¹ | 1080 s | 925 s |

¹ Seed 1. Seed 0 took 1341 s while the diagnostic renders shared the GPU.

### Six-camera six-laser rig (6 poses, 36 views and 36 laser frames)

| | A, soft table | B90, white cell | B90d, cell + dark disc | C90, white kit |
|---|---|---|---|---|
| whole markers found | 69.2 % ± 0.1 | 67.0 % ± 0.1 | 69.7 % ± 0.2 | 70.6 % ± 0.3 |
| views lost | 14 ± 1.4 of 36 | 21.5 ± 2.1 | 17 ± 0 | 14.5 ± 0.7 |
| centre error, RMS per axis | 0.101 ± 0.001 px | 0.121 ± 0.000 | 0.112 ± 0.000 | 0.125 ± 0.001 |
| structured part / white part | 0.098 / 0.013 | 0.113 / 0.019 | 0.107 / 0.016 | 0.118 / 0.021 |
| left after the per-view affine part | 0.048 | 0.082 | 0.065 | 0.086 |
| **reprojection, mean 2-D** | **0.0563 ± 0.0000 px** | **0.0728 ± 0.0010** | **0.0663 ± 0.0006** | **0.0782 ± 0.0003** |
| reprojection, RMS per axis / RMS 2-D | 0.047 / 0.066 | 0.081 / 0.114 | 0.065 / 0.091 | 0.085 / 0.120 |
| **model error against the truth, RMS per axis** (mean 2-D) | **0.0899** (0.105) | **0.0905** (0.103) | **0.0909** (0.107) | **0.0915** (0.103) |
| the same with `distortion_aware` | 0.0605 (0.070) | 0.0602 (0.067) | 0.0616 (0.072) | 0.0559 (0.065) |
| focal length, worst camera | 7.1e-4 | 9.4e-4 | 6.8e-4 | 9.4e-4 |
| principal point, worst camera | 0.78 ± 0.01 px | 0.98 ± 0.04 | 0.54 ± 0.06 | 1.24 ± 0.06 |
| rig extrinsics, worst camera | 0.041° / 0.14 mm | 0.038° / 0.13 mm | 0.040° / 0.14 mm | 0.052° / 0.14 mm |
| hand-eye | 0.010° / 0.13 mm | 0.015° / 0.11 mm | 0.019° / 0.16 mm | 0.023° / 0.10 mm |
| laser planes, normal: worst (median) camera | 0.021° ± 0.006 (0.012°) | 0.025° ± 0.008 (0.011°) | 0.026° ± 0.005 (0.012°) | 0.052° ± 0.004 (0.011°) |
| laser planes, distance: worst (median) camera | 0.067 mm (0.056) | 0.068 mm (0.057) | 0.066 mm (0.054) | 0.076 mm (0.068) |
| white / black at the markers, DN of 255 | 73 / 24 | 109 / 68 | 79 / 26 | 98 / 53 |
| Michelson contrast, median (10th percentile of views) | 0.53 (0.37) | 0.28 (0.17) | 0.49 (0.18) | 0.30 (0.24) |
| veil, median of frames (worst view) | 8.3 (30) DN | 49.2 (58) | 6.7 (71) | 37.1 (43) |
| pixels at the top code, mean (worst image) | 0.0 % (0.01 %) | 0.3 % (3.4 %) | 0.3 % (3.4 %) | 0.3 % (3.3 %) |
| render σ / sensor σ, white (black) | 0.09 (0.09) | 0.22 (0.25) | 0.29 (0.13) | 0.18 (0.15) |
| ring edge width, median (10–90 %) | 4.9 px (2.9–7.0) | 4.7 (2.9–6.8) | 4.7 (2.9–6.8) | 4.7 (2.9–6.6) |
| wall time of one realisation | 1695 s | 2742 s | 2957 s | 2760 s |

Notes on the six-camera table:
- The laser rows come from the joint solve (`rig_handeye_laserline`). Its target residuals and
  model error equal the `rig_handeye` headline's to 1e-4 px.
- The laser frames are the same in every arm: background 1.2–1.4 DN, stripe peak 20 / 91 / 212 DN
  (10th / median / 90th percentile), the same 6 % of stripe columns at the top code.
- Whole markers found, by height (both seeds; across arms):

  | height | 75 mm | 100 mm | 125 mm | 150 mm | 175 mm |
  |---|---|---|---|---|---|
  | found | 92–95 % | 76–87 % | 79–84 % | 58–60 % | 54–58 % |

### Ranking, and which differences exceed the seed scatter

The seed scatter is pooled over a rig's four arms (4 degrees of freedom). A difference between two
arms is **resolved** when it exceeds 2.78 times its standard error, the two-sided 95 % point of
Student's t at 4 degrees of freedom. With two seeds, a resolved difference is one the noise is
unlikely to have made. It is not a large-sample certainty.

**Three-camera rig.**
- **Reprojection: A best by 0.004–0.005 px.** Resolved against each other arm (standard error
  0.0003). Among the cell arms, B90 is worse than C90 by 0.0009 (resolved); B90d and C90 are not
  resolved.
- **Centre error: A best by 0.002–0.003 px.** Resolved; the cell arms are not resolved among
  themselves.
- **Model error against the truth (plain).** A and B90 tie. B90d and C90 are worse by
  0.0013–0.0019 px (resolved, but 2–3 % of the value).
- **Model error with `distortion_aware`.** A 0.0174 is best. A against B90d is not resolved. B90 is
  worst, by 0.0017–0.0027 (resolved).
- **Markers found.** Only C90 against A is resolved (+0.8 points).

**Six-camera rig.**
- **Reprojection: A 0.0563 < B90d 0.0663 < B90 0.0728 < C90 0.0782.** Every pair is resolved
  (standard error 0.0006).
- **Centre error: the same order** (A 0.101 < B90d 0.112 < B90 0.121 < C90 0.125). Every pair is
  resolved.
- **Model error against the truth (plain).** No difference is resolved (0.0899–0.0915, standard
  error 0.0013).
- **Model error with `distortion_aware`.** C90 is best, 0.0559, by 0.004–0.006 against each other
  arm (resolved). The other three are not resolved among themselves.
- **Markers found: C90 70.6 % > B90d 69.7 % ≈ A 69.2 % > B90 67.0 %.** Resolved, except
  B90d against A.
- **Laser planes.** C90's worst normal (0.052°) and median distance (0.068 mm) are worse than the
  other arms' (0.021–0.026°, 0.054–0.057 mm), by more than 2.78 times their scatter. The C90 solve
  uses 20 300 laser pixels against 14 900–16 400 in the other arms. Why was not isolated.

What the ranking says for illumination:
- On these renders, the static soft table gives the lowest reprojection and centre error on both
  rigs.
- The white cell's veil costs contrast and adds centre error that the calibration leaves in its
  residual. It does not move the model error against the truth (below). The dark disc takes back
  about 40 % of that cost on the six-camera rig. (Wording corrected 2026-12-21; see
  [p29_white_cell_rejudged.md](p29_white_cell_rejudged.md).)
- The white kit finds the most markers on the six-camera rig, but has the largest residuals there.
- The model error against the truth, the quantity that matters, barely depends on the light: the
  detector's bias sets it.

### The verdict against 0.1 px

| rig | reprojection, mean 2-D | verdict | model error against the truth, mean 2-D (plain / `distortion_aware`) |
|---|---|---|---|
| three-camera | 0.017–0.021 px, every arm | **PASS** in every arm | 0.060–0.062 / 0.015–0.017 px |
| six-camera | 0.056–0.078 px, every arm | **PASS** in every arm | 0.103–0.107 / 0.065–0.072 px |

- The objective as stated, the reprojection, passes for every set-up on both rigs.
- The six-camera rig's RMS 2-D (0.091–0.120 px) exceeds 0.1 px in B90 and C90. The station record
  and the owner's figure use the mean.
- The reprojection is not a measure of accuracy here. Against the truth, the six-camera
  calibration is about 0.1 px off as a mean 2-D length. calibration-rs's `distortion_aware` pass,
  a released 1.5.0 option, brings that to 0.065–0.072 px, and the three-camera rig to
  0.015–0.017 px.

## The ring centres' structured error: lens distortion

The centre error is almost all structured. Three-camera: 0.065–0.069 px of 0.067–0.070 px. Its
largest part is the same in every arm and does not need the light to explain it.

**What it is.**
- Fitted per camera image, an offset and a linear map of the image position describe most of it
  (the "per-view affine part" row). What is left is 0.014–0.021 px (three-camera) and
  0.048–0.086 px (six-camera).
- The linear map is an isotropic shrink toward the image centre.
- Its size goes with the square of the marker's size in the image, that is with 1/z², where z is
  the target's distance. Three-camera, noise-free: a scale of −1.7…−1.95 × 10⁻³ at 100 mm and
  −2.1 × 10⁻⁴ at 300 mm, a ratio of 8.6 against (300/100)² = 9.

**What it is not.** These were measured on noise-free renders of two three-camera poses (100 and
300 mm) under the table, as centre error per axis against the truth:

| variant | centre error | left after the per-view affine part |
|---|---|---|
| the realistic lens's blur, supersampling 2 | 0.0867 px | 0.0117 |
| the same, supersampling 1 | 0.0863 | 0.0141 |
| sharp, supersampling 2 | 0.0772 | 0.0105 |
| sharp, supersampling 1 | 0.0850 | 0.0166 |
| sharp, supersampling 1, cos⁴ falloff on / off | 0.0850 / 0.0849 | 0.0166 / 0.0167 |
| sharp, supersampling 1, no display pixels | 0.0861 | 0.0164 |
| sharp, supersampling 1, no cover | 0.0744 | 0.0156 |
| sharp, supersampling 1, no cover, **no lens distortion** | **0.0189** | 0.0074 |

What the table shows:
- Blur, supersampling, falloff, the display's pixels and the cover move the centre error by at
  most 0.01 px.
- Zeroing the scene's distortion removes three quarters of it.

**The mechanism** consistent with this:
- Barrel distortion compresses a ring's image more on its side away from the image centre than on
  its side toward it.
- The photometric centre (a weighted centroid of the ring's image) therefore lands nearer the
  centre than the distorted projection of the ring's true centre.
- The shift grows with the ring's size squared.

The bias is longstanding: the station record's three-camera renders show it too (re-analysed for
this record). That record's centre errors of 0.07 / 0.08 px σ were mostly this bias, not noise.

**Why the reprojection hides it.**
- A shrink of a view is close to a change in the target's distance, so the per-view target poses,
  the focal length and the distortion absorb most of it.
- They absorb it only approximately, because the shrink goes with 1/z² while a pose change goes
  with 1/z.
- What is absorbed leaves the parameters off, and their model off the truth by 0.065 / 0.09 px
  per axis. What is not absorbed is what the reprojection shows.

**calibration-rs already has the remedy.** `detector.ringgrid.distortion_aware` (calibration-rs
1.5.0, dataset runner) calibrates from the plain detections, detects every image again through the
lens it found, and calibrates again. On these images, through `etendue real calibrate` with the
real runs' configuration otherwise unchanged:

| | three-camera | six-camera |
|---|---|---|
| points used (plain → aware) | 1683–1702 → 1784–1787 | 3501–3696 → 3636–3761 |
| detected centre against the truth, RMS per axis (plain → aware) | 0.067–0.070 → 0.021–0.028 px | 0.101–0.125 → 0.075–0.101 px |
| model error against the truth, RMS per axis (plain → aware) | 0.065–0.067 → 0.017–0.020 px | 0.090–0.092 → 0.056–0.062 px |
| reprojection, mean 2-D (plain → aware) | 0.017–0.021 → 0.015–0.020 px | 0.056–0.078 → 0.054–0.076 px |

Notes:
- The plain runner and `etendue calibrate` agree on the model error to 3 × 10⁻⁴ px.
- The real runs' configurations do not turn the option on. Their parameters carry the same kind of
  bias, of a size these renders cannot give (their distortion and their poses are their own).
- This is a configuration choice for the real runs. It is not an etendue defect, and nothing was
  changed here.

## What limits each arm

- **Every arm, both rigs: the distortion bias above.** It sets the model error against the truth
  (0.065 / 0.09 px per axis) independently of the light.
- **Three-camera rig.**
  - **A**, soft table:
    - only the bias;
    - the table's mirror image in the cover reaches 102 DN in the worst view (a bright band, 117 DN
      spread within a view), but the detector loses no view to it.
  - **B90**, white cell:
    - the cell's mirror image in the cover is a near-uniform veil of 55 DN, which halves the
      contrast (0.38);
    - what the cameras see of the lit cell beyond the target puts 19 % of the frame at the top
      code, at the power set for the six-camera rig (the markers stay at 160 DN);
    - adds 0.007 px to the error left after the per-view affine part.
  - **B90d**, white cell with the dark disc:
    - the disc removes the veil where it reaches (4.4 DN median), but in the worst view the mirror
      cone misses it (72 DN);
    - contrast 0.63;
    - about the same residual as C90.
  - **C90**, white kit: veil 42 DN, uniform (spread 7 DN), contrast 0.39.
- **Six-camera rig.** The lost markers (about 30 % overall, 40–46 % at 150–175 mm) and the error
  a calibration cannot absorb.
  - **The lost markers come from the optics, not the light.** They depend on height, not arm.
  - At the far end of the range the markers are smallest. The lens, focused at 137–144 mm from the
    image plane, blurs them most there: ring edges up to 7 px wide (the real images: 6.9 px).
  - **A**, soft table: veil 8 DN; the error left after the per-view affine part is 0.048 px.
  - **B90**, white cell:
    - veil 49 DN, contrast 0.28;
    - the most lost views (21.5 of 36);
    - the error left after the per-view affine part rises to 0.082 px.
  - **B90d**, white cell with the dark disc:
    - veil 6.7 DN median but 71 DN in its worst view;
    - 10th-percentile contrast 0.18;
    - the error left after the per-view affine part is 0.065 px.
  - **C90**, white kit:
    - veil 37 DN, the most markers found;
    - but the largest residual (0.086 px after the per-view affine part);
    - the worst laser planes.
    - The white housing around the lens fronts (0.03 in every arm) appears in the cover's mirror
      image next to dark spots. That gives a contrast that varies within a marker, which shifts
      its centre locally. This is the likely cause, not isolated.

## The render's and the sensor's noise

The white part of the centre error is the scatter between the two full renders of each arm and
rig. Each seed changes both the render's samples and the sensor's noise, so this white part holds
both. Their pixel noise was separated:
- half the variance of the two seeds' frame difference is the total noise;
- minus the sensor model's variance, at the same level, leaves the render's.

| | render σ / sensor σ, white (black) | render's share of the image's noise variance | render's part of the white centre error, at most | sensor's part |
|---|---|---|---|---|
| three-camera A | 0.12 (0.00) | 1.5 % | 0.0012 px | 0.0095 px |
| three-camera B90 | 0.22 (0.14) | 1.8–4.6 % | 0.0018 | 0.0084 |
| three-camera B90d | 0.24 (0.17) | 2.8–5.3 % | 0.0021 | 0.0091 |
| three-camera C90 | 0.17 (0.14) | 1.8–2.9 % | 0.0018 | 0.0103 |
| six-camera A | 0.09 (0.09) | 0.8–0.9 % | 0.0012 | 0.0129 |
| six-camera B90 | 0.22 (0.25) | 4.7–6.0 % | 0.0047 | 0.0187 |
| six-camera B90d | 0.29 (0.13) | 1.6–7.7 % | 0.0045 | 0.0157 |
| six-camera C90 | 0.18 (0.15) | 2.1–3.0 % | 0.0037 | 0.0211 |

How the last two columns are computed:
- They split the white centre error in proportion to the noise variance, taking the larger of the
  white and black shares.
- This assumes the centre's noise follows the pixels' noise. The render's noise is somewhat
  correlated between neighbouring pixels at supersampling 2, which can weigh it more.

What the table says:
- The sensor makes the white part: 95–99 % of its variance.
- The white part (0.009–0.021 px) is in turn small against the structured part (0.065–0.118 px).

## What a round costs and what it could cost

These figures come from the logs of the renders above. No render was added. Machine: Apple M4 Pro,
Cycles on the GPU. Per pose, seed 1:

| | six-camera, table | six-camera, cell | three-camera, table | three-camera, cell |
|---|---|---|---|---|
| camera frames in Blender | 6 × 43.3 s | 6 × 68–74 s | 3 × 19.5 s | 3 × 28–35 s |
| final-gather bake | none | 9–11 s | none | 9–11 s |
| laser frames | 6 × 0.33 s | 6 × 0.35 s | none | none |
| etendue after Blender (remap, blur, sensor, laser compositing, PNGs) | 19 s | 19 s | 1 s | 1 s |
| wall time per pose | 283 s | 457–493 s | 76 s | 113–135 s |

### What a frame's time is made of

These ratios come from the noise-free diagnostic renders above (three-camera, table, two poses).
Those renders shared the GPU with this record's queue, so their absolute times are inflated; only
the ratios mean anything.

- **Supersampling 2 against 1.**
  - Cost: 32.0 s against 5.4 s per frame with blur, 36.9 s against 8.6 s sharp. That is 4.3–5.9×,
    so supersampling 2 is 77–83 % of a frame.
  - Effect on the result: the total centre error is unchanged (0.0867 against 0.0863 px). The part
    left after the per-view affine part changes by 0.002 px (0.0117 against 0.0141).
- **The cover** (its mirror image as its own view layer, and next-event light through it).
  - Cost: 8.6 s with it against 2.2 s without, sharp at supersampling 1 (3.9×). The probes agree:
    a covered frame took 48 s, a bare one 18.6 s.
  - The mirror layer's own cost was not isolated: no variant kept the cover without it.
  - Effect on the result: the centre error moves by 0.011 px (0.0850 with, 0.0744 without). The
    real target has its cover, so it stays. Step 1d showed the mirror layer changes the noise, not
    the levels: it is what keeps the render's noise at 1–8 % of the image's.
- **The enclosure.**
  - Cost: a frame in the cell takes 1.45× (three-camera) to 1.57× (six-camera) one under the table,
    plus the bake of 9–11 s per pose (2–8 % of a pose).
  - The cell arms are the enclosure, so it cannot be dropped for them.
- **The laser frames.**
  - Cost: 36 × 0.35 s = 13 s per six-camera realisation in Blender (under 1 %), plus their share of
    the 113 s etendue takes after Blender.
  - They alone give the laser planes.

### This round, and what could be dropped

- **This round.** 16 realisations, 7.7 hours of wall time: 2 seeds × 4 arms × 2 rigs, on the
  reduced pose sets.
  - The station record's full pose sets at three seeds would have taken about 27 hours.
  - The planned third seed was cancelled for its cost.
- **Seeds.**
  - The seed scatter of the reprojection is 0.0000–0.0010 px. The six-camera arms differ by
    0.005–0.022 px, so one seed would have ranked them.
  - On the three-camera rig, one seed would have resolved A against the rest (0.004–0.005 against
    a scatter of at most 0.0003). The smallest differences (0.001 px) would not be resolved.
  - A second seed is what makes "resolved" checkable at all.
- **Supersampling 1** would cut the Blender time of a frame by roughly 4–6×.
  - Its effect, 0.002 px on two noise-free poses, is below every six-camera difference above, but
    comparable to the smallest three-camera ones.
  - Before adopting it for illumination rounds, it should be checked on one full arm against this
    record.
  - Estimate: a single-seed round of both rigs' four arms at supersampling 1 would take about
    1 hour instead of 3.9. This is an extrapolation from the ratios above, not measured.
- **Samples.** Not varied here. Halving 256 would double the render's share of the noise variance,
  to 2–15 %, if Cycles' noise scales as usual. The sensor would still dominate.

## What the earlier 0.062 / 0.031 px become

| | station record | this record, A (soft table, its design) | this record, the cell arms |
|---|---|---|---|
| three-camera, mean reprojection | 0.031 px (19 poses) | 0.0165 px (8 poses) | 0.0205–0.0214 px |
| six-camera, mean reprojection | 0.062 px (15 poses) | 0.0563 px (6 poses) | 0.066–0.078 px |
| three-camera / six-camera, model error against the truth, RMS per axis | not measured | 0.065 / 0.090 px | 0.066–0.067 / 0.090–0.092 px |

**Why the reprojection fell, though the sensor is louder (1.8× and 3.4× in σ).** The earlier
figure carried the path tracer's own noise under the cover (15 % per pixel on white). Step 1
removed it, and the measured sensor adds back less than was removed:
- now, the three-camera rig's whole white part is 0.0096 px per axis, and its reprojection
  0.0137 px RMS per axis;
- then, the reprojection was 0.025 px RMS per axis.

The realistic lens raises the six-camera blur from 4.3 to 4.9 px edge width. The cell arms'
veil raises the six-camera figure above the earlier one.

**What does not change.** The pose subsets are not the station record's sets, so the two are not
compared pose for pose. Either way the earlier figures, like these, did not show the model's
distance from the truth: about 0.065 px (three-camera) and 0.09 px (six-camera) per axis, set by
the detector's distortion bias.

## The set-up

### The arms

Every arm is the same station: the sensor looking upward, the FR5 holding the e-paper reader above
it, and the reader's ring grids under their clear 1.55 mm cover. Only the light differs.
- "Dark kit" and "white kit" are the reflectances of what stands in the cell: the robot, its
  pedestal and the sensor's housing.
- The lens fronts and laser windows are 0.03 in every arm.

| arm | what it is | light at 405 nm |
|---|---|---|
| **A**, soft table | the station's design: calib-light's flat diffuser annulus around the sensor, in the plane of the entrance pupils, emitting upwards. Luminous from 90 to 350 mm from the axis, with 100 mm raised-cosine edges. No enclosure and no housing modelled (as the station record) | 6.86 W |
| **B90**, white cell, white floor | a 1 × 1 × 1 m matte cell around robot and sensor, every face (walls, ceiling, floor) ρ 0.90. Four 10 × 800 mm strips in coves under the ceiling, hidden from every camera and every mirror ray of the target. Dark kit: robot and pedestal 0.25, housing 0.10 | 29.97 W |
| **B90d**, white cell, dark disc | B90 with a matte disc on the floor, ρ 0.03, radius 250 mm, centred on the sensor's axis. This is g28's recommendation, sized to the target's mirror cone at 175 mm and 24° | 40.42 W |
| **C90**, white kit | B90 with the white kit: robot, pedestal and housing 0.80. This is g28's distinct arm | 14.78 W |

- **The cell** is g28's (`white_cell_study/cell.py`, its arms B90 and C90). Its strips' power is
  set so the six-camera set's median target irradiance equals the table's (9.38 W/m²). The same
  power serves both rigs, as the table does.
- **The dark disc's power** was measured here.
  - Method: the target's irradiance in B90 and in B90d, from noise-free probes (both inks 0.2, no
    cover, sharp) of the six-camera rig's 15 representative poses, cameras 0 and 3.
  - Result: B90 gives 1.349× B90d's (median of 30 views, 1.20–1.41).
  - So B90d's strips get 29.97 × 1.349 = 40.42 W.

### The optics (blur on for every camera)

The station's documents state no lens. Each camera's blur is therefore the lens `etendue real blur`
fitted on that camera's real captures (P25b):
- the replay cells' `blur` sections, resolved by `real/replay/blur.rs` into the photometric
  document's `blur.<camera>.optics`;
- mapped camera by camera onto the station's cameras, which are the same calibrated rigs.

Checks of that mapping: the six-camera tilts agree to 1e-17 rad. The three-camera lens is focused
at 183 mm, against the station record's 180 mm.

| rig | lens | f-number | focus (from the image plane) | pupil magnification | sensor tilt (physical) | blur floor σ |
|---|---|---|---|---|---|---|
| three-camera | 4.8 mm class, thin lens | 4.0 | 183 mm | 1 (not fitted) | none | 0.45–0.57 px |
| six-camera | 7.7–7.8 mm class | 3.06–3.20 | 137–144 mm | 2.13–2.65 | 11.5–13.0° about the camera's x (the calibrated Scheimpflug tilt at that pupil magnification, turned by the fitted azimuth) | 0.62–0.71 px |

- **Levels**: the station's f/4 (the photometric documents' exposure), as the station record did.
- **Blur margin**: derived (P29 step 1d).
- **How blurred the frames are**, measured on them:
  - the rings' outer edge is 2.6–2.9 px wide on the three-camera frames (median; 10th–90th
    percentile 2.2–3.7 px);
  - it is 4.7–4.9 px (2.9–7.0) on the six-camera frames, where the real six-camera images have
    4.7 px (2.8–6.9) (the station record's twin check; the station record's nominal lens gave
    4.3 px);
  - a Gaussian blur of σ makes an edge σ·√(2π) wide, so σ is 1.0–1.2 px and 1.9–2.0 px, the pixel's
    aperture included.

### The sensor, the render, the seeds

- **Sensor**: the measured readout (p29_real_noise.md, applied in step 1d).
  - Six-camera: 0.028 DN/e⁻ at 8 bits, read noise 7.5 e⁻, black 0 DN.
  - Three-camera: 0.097 DN/e⁻, 8.2 e⁻, black 2 DN.
  - Target frames at the station's exposure, scaled so the levels are the design's.
  - Six-camera laser frames: 90 µs × 0.277 at gain 4 relative, with the table or cell left on;
    lasers 40 mW (station record).
- **Render**: Blender 5.2.2, Cycles on the GPU, **256 samples per pixel**, every default of main:
  - next-event light through the cover;
  - the cover's mirror image as its own view layer;
  - supersampling 2;
  - an enclosure by final gather.

  The command is `etendue render --photometric … --samples 256 --seed k`.
- **Seeds: two full renders per arm and rig, seeds 0 and 1.**
  - Each seed changes Cycles' sampling (`--seed`) and the sensor's noise (the photometric
    document's `seed`) together. Everything else (poses, blur, light) is identical between seeds,
    so the scatter over seeds is the noise's.
  - **No realisation is a sensor-only re-roll.** etendue develops a frame (remap, blur, sensor) in
    the same command that renders it. It has no path that applies the sensor again to kept EXRs
    without new production code, so none was built. The EXRs were deleted as the renders went, for
    disk space.
  - A planned third full render was cancelled for its cost. The render's noise is 1–8 % of the
    image's variance, so a third Blender render adds little that a sensor re-roll would not.

### The poses

The poses are a subset of the station record's representative sets: rendering them whole at three
seeds would have taken about 27 hours.

| rig | poses | views | which |
|---|---|---|---|
| three-camera | 8 of 19 | 24 | level at 100, 200, 300 mm; 12° at 100 and 300 mm; 24° at 150 mm and at 250 mm (two azimuths) |
| six-camera | 6 of 15 | 36 (and 36 laser frames) | level at 75, 125, 175 mm; 10° at 125 mm; 24° at 100 and 150 mm (three tilt azimuths in all) |

### Detection and calibration

As the station record:
- **Detection**: `etendue detect --ringgrid-centers photometric`, calibration-rs 1.5.0's
  ring-grid detector with photometric centres, the real runs' method. Laser stripes by etendue's
  extractor.
- **Calibration**: `etendue calibrate --cover-model auto` with the rig's procedure.
  - `rig_handeye` (intrinsics and rig refined) for both rigs: the station record's headline.
  - For the six-camera rig also `rig_handeye_laserline`, the joint solve with the six laser planes:
    the station record's laser rows.
- **Added: calibration-rs's own dataset runner** (`etendue real calibrate`) on the same images.
  - It uses the real runs' detector and configuration: photometric centres, the camera model and
    fixed distortion terms of the real runs, the stated cover, and the six-camera runs' blur shift.
  - It ran twice: once as the real runs do (plain), and once with
    **`detector.ringgrid.distortion_aware`**.
  - Both are calibration-rs 1.5.0's released behaviour.

## What is measured

- **Whole markers found.**
  - Of the markers whose outer ring lies entirely inside the image, the share the detector
    returned.
  - A view is **lost** when it has at least 20 whole markers and under 80 % of them were found.
- **Centre error.**
  - Definition: a detected ring centre minus the true pixel of that ring's centre, from the
    analytic ground truth, through the cover. Taken over every detected marker; none was over
    2 px.
  - Given as RMS **per axis** (the RMS of the x and y components pooled).
  - **Split over seeds**:
    - For each marker seen in both seeds, the mean error over the seeds is its **structured** part:
      what the image does to that marker every time (blur, distortion, geometry).
    - The scatter about that mean is the **white** part: the noise, the render's and the sensor's.
    - The structured RMS is corrected for the share of the noise left in a two-seed mean (σ²/2).
  - **Per-view affine part**: the part of the centre errors that an offset and a linear map of the
    image position describe, fitted per camera image. Also given: what is left about it.
- **Reprojection error** (the owner's 0.1 px).
  - Definition: the residual of the final calibration, the detected centre minus the calibrated
    model's projection of that point, over every point used.
  - Given as the station record did, the **mean 2-D** residual length, and also as RMS per axis and
    RMS 2-D.
- **Model error against the truth.**
  - Definition: the calibrated model's projection of each observed point, minus that point's true
    pixel. The model includes every estimated parameter: intrinsics, distortion, rig, hand-eye, the
    target's mounting.
  - This, not the reprojection, is how far the calibration is from the camera.
  - Given as RMS per axis, and as a mean 2-D length.
- **Parameter errors** against the scene's truth, as the station record reports them:
  - focal length (relative, worst camera);
  - principal point (worst camera, 2-D px);
  - rig extrinsics (worst camera, rotation ° and translation mm);
  - hand-eye (° and mm);
  - for the six-camera rig, each camera's laser plane (normal °, distance mm; worst and median
    camera).
- **Image statistics.**
  - **White and black level** at the markers: the 90th and 10th percentile of the pixels within
    0.6 pitch of each detected centre, median over views, in DN of 255.
  - **Michelson contrast**: (white − black)/(white + black).
  - **Pixels at the top code**: the share of the whole frame at the top code.
  - **The veil**: the cover's mirror image alone, from noise-free probes with both inks at 0, in DN
    of the frame. Given as the median over the frame, and the worst view's median.
  - **The render's own noise against the sensor's**: see "The render's and the sensor's noise".
  - **Ring edge width**: the 10–90 % rise of the rings' outer edge, measured on the frames.

## Not done

- **A third full render, and sensor-only re-rolls.** The first was cancelled for its cost; for the
  second there is no path without new code (see "Seeds").
- **The full pose sets and the long-range ring.** About 27 hours.
- **The dark disc's power** was set from cameras 0 and 3 of the six-camera rig only.
- **The cost of the mirror layer alone** (a cover without it) was not isolated. Supersampling 1 was
  tried only on two noise-free poses, not on a full arm.
- **`distortion_aware` in `etendue calibrate`.** It exists only in calibration-rs's dataset runner,
  so it was run there.
- **Defects.** None found in the render or the pipeline, and no code changed. The distortion bias is
  the detector's, with a remedy calibration-rs already offers. It is a configuration decision for
  the real runs.

## When and where

- **Measured** 2026-12-19/20 on commit `f8b1e41` (main, P29 step 1d). This record adds no code.
- **Tools**: calibration-rs 1.5.0; Blender 5.2.2; Apple M4 Pro.
- **Scripts**: local and git-ignored, as the station record's. They build the cells from g28's
  `white_cell_study/cell.py` and the station project, and run, per cell and seed:

```bash
etendue gt <cell>/scene.json <cell>/scenario.json -o <ds>
etendue render <cell>/scene.json <cell>/scenario.json -o <ds> --photometric <photometric_seed_k>.json --samples 256 --seed k
etendue detect <ds> --ringgrid-centers photometric
etendue calibrate <ds> --cover-model auto --procedure rig3_e2h            # rig_handeye, both rigs
etendue calibrate <ds> --cover-model auto --procedure rig6_laser_e2h      # rig_handeye_laserline, six-camera
etendue real calibrate <ds>/real_plain.json --config <cfg> -o <run>        # plain and distortion_aware
```

- **Data**: private data enters only as the fitted lens parameters and the measured readouts, both
  given above as ranges.
