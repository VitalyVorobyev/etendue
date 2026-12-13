# G25.2, G25.3: the blur operator against the exact image; the detector's blur constant

- **Gate G25.2** (P25b), thresholds set by the owner before measuring: the production blur against
  the exact (pupil-sampled) image of a planar target, for plain and coded ring grids and a
  chessboard, sensor tilts 0°, 5° and 15°, both sides of focus, σ 0.5–4 px: the images differ by
  **less than 0.5 % of the contrast**; the detector's σ **within 2 %**; centres **within
  0.005 px**; **identical detection sets**.
- **Gate G25.2, detector criteria restated on 2026-12-13 by the owner's decision, after the
  measurements** ("0.005 px per feature is not realistic"; the original gate and its verdicts are
  kept below). Per case, production image against reference image, over the features **stable on
  the reference** (neither unstable, multimodal across the dithers, nor marginal, found at
  25–75 % of the reference's dithers):
  - (a) the **common shift**, the translation `t` of an affine fit `d ≈ t + A (x − x̄)` to the
    matched centre differences: **|t| ≤ 0.005 px**;
  - (b) the fit's **residual RMS ≤ 1.5 × the detector's noise floor** on the same image: the same
    statistic between the reference and the reference plus noise matched to the measured RMS
    image difference, two seeds, pooled (`√(mean rms²)`);
  - (c) **identical detection sets** over those features, the excluded features counted per case;
  - (d) the detector's σ **within 2 %**, as the median over those features of
    `|σ_production / σ_reference − 1|` (the restatement did not mention σ: the threshold is kept,
    evaluated as a median).

  The image criterion (0.5 % of the contrast over the whole frame, at the default 4×) is
  unchanged. A case with fewer than four stable features matched has no fit: it is not judged.
- **Gate G25.2, criteria (b) and (d) restated again on 2026-12-13 by the owner's decision, after
  the first restatement's numbers; its wording and verdicts are kept below.** (a), (c) and the
  image criterion stay as above.
  - (b) the affine fit's **residual RMS ≤ 0.01 px** per case, an absolute limit. Reason: the
    noise floor shrinks as the two images agree, so a ratio to it penalised closer agreement;
    real detectors are accurate to a few hundredths of a pixel. The floor and the ratio are still
    printed, as information, not gated.
  - (d) the detector's σ **within 5 %**, as the median over the stable features of
    `|σ_production / σ_reference − 1|` per case. Reason: the same tolerance the real-data blur
    gate G25.5 uses for a camera's median σ.
  - Part of the criterion: a case with nothing stable to judge (fewer than four stable features
    matched, so no fit) is reported, not counted.
- **Gate G25.3**: `k = σ_det / σ_model` per target kind, its mean and spread over σ; a constant if
  stable within **±0.02**, otherwise the curve and a proposal for carrying it.
- **Result (gate as restated twice, calibration-rs 1.2.0): G25.2 PASS at 4× in all 68 judged
  cases; 4 coded cases not judged.** Re-judged from the kept output of the first restatement's
  run (nothing re-run: every case's residual RMS and median σ are in its lines). Per target at 4×:

  | target | judged / cases | pass | (a) worst \|t\| | (b) worst residual RMS | (c) sets identical | (d) worst median σ | residual / floor (not gated), worst |
  |---|---|---|---|---|---|---|---|
  | plain ring grid (hex) | 24 / 24 | **24** | 0.0020 px | 0.0022 px | 24 of 24 | 3.64 % | 2.84 |
  | coded ring grid | 20 / 24 | **20** | 0.0040 px | 0.0055 px | 20 of 20 | 0.22 % | 1.91 |
  | chessboard | 24 / 24 | **24** | 0.0032 px | 0.0067 px | 24 of 24 | 0.19 % | 1.89 |

  The largest residual RMS is 0.0067 px (chessboard, 15°, far, σ 4 px), two thirds of the limit.
  **The worst median σ is 3.64 % (plain ring grid, 15°, far, σ 1 px)**: within the 5 % now, over
  the first restatement's 2 % (it failed that case alone); every other case is at 2.37 % or less
  at either scale. Detail in "G25.2 restated again" below.
- **Result (first restatement, calibration-rs 1.2.0; history): G25.2 FAIL in 22 of 72 cases at 4×, all on
  (b) but one on (d); (a) and (c) pass in every judged case, the image criterion in all 72.** Per
  target at 4× (judged cases):

  | target | judged / cases | pass | (a) worst \|t\| | (b) worst residual / floor, cases ≤ 1.5 | (c) sets identical | excluded (unstable, marginal) | (d) worst median σ, cases within 2 % |
  |---|---|---|---|---|---|---|---|
  | plain ring grid (hex) | 24 / 24 | **13** | 0.0020 px | 2.84, 14 of 24 | 24 of 24 | 5, 43 | 3.64 %, 23 of 24 |
  | coded ring grid | 20 / 24 | **17** | 0.0040 px | 1.91, 17 of 20 | 20 of 20 | 76, 40 | 0.22 %, 20 of 20 |
  | chessboard | 24 / 24 | **16** | 0.0032 px | 1.89, 16 of 24 | 24 of 24 | 3, 0 | 0.19 %, 24 of 24 |

  The failures of (b) lie where the floor is smallest: the sharpest sources (10 of the 21 at
  σ 0.5 px), where at 4× the images differ by about 0.005 % of the contrast RMS and the floor is
  0.00005–0.0007 px; the largest residual among them is 0.0049 px (chessboard, 15°, σ 2 px, floor
  0.0027 px). (d) fails once (plain ring grid, 15°, far, σ 1 px: 3.64 %). Four coded cases are not
  judged: every reference ring there is unstable (whole cases whose centres take one of two values
  across the dithers in both images, as on 1.1.0). Detail in "G25.2 restated" below.
- **Result (original gate, re-measured on calibration-rs 1.2.0): FAIL at 4× on the detector
  criteria in 28 of 72 cases** (17, 13, 14 pass of 24: plain, coded, chessboard), the image
  criterion passing in all 72 (0.311 % at worst); every statistic of table (i) below as on 1.1.0
  to the printed digit except the chessboard's worst σ (0.62 %, 0.58 % on 1.1.0) and the image
  maxima in the last digit; so are (ii) and (iii) but for one last digit.
- **Result on calibration-rs 1.1.0 (re-measured after the review of PR #112; history).** **G25.2:
  FAIL on the detector criteria in 28 of 72 cases at the gate's 4×; the image criterion passes in
  all 72** (0.31 % of the contrast at worst over the whole frame, borders included, 0.027 % RMS).
  At the replay's 2× the image criterion fails (1.09 %). All 72 cases are measured (the plain ring
  grid on a hexagonal lattice; on the rectangular one 12 cases had no features). With the frame's
  margin and a converged reference, the coded ring grid's centres are within 0.0163 px (0.44 px at
  the first run) and the chessboard's within 0.0265 px; the failures are set differences of
  marginal features, centres at σ 4 px and at 15°, and σ on the hexagonal grid at 15°. Beside the
  gate: without unstable and marginal features the sets are identical everywhere at 4×; the
  centres' translation is ≤ 0.0033 px and their affine residual ≤ 0.0067 px RMS, against a noise
  floor of ≤ 0.0042 px and ≤ 0.0059 px (target-wide maxima, not per case). **G25.3: not a
  constant** for any target kind (k from 1.05–1.07 at σ 0.5 px to 1.12–1.37 at 4 px);
  defocus-only tables for the boards predict the detector's σ within 0.6 % RMS up to 5° of tilt,
  2–5 % RMS at 15°. G25.3 stands as FAIL and open: no constant detector ratio exists; the ratio
  is fitted per camera from a real run (P25b PR 2) and judged by G25.5.
- Measured: the gate as restated twice re-judged on 2026-12-13 from the kept output of the run
  below (its `G25 {json}` lines; branch `p26d/gates-restated-2`, harness at `521da35`, which
  asserts it). The first restatement and the original gate on calibration-rs 1.2.0 on 2026-12-13, branch
  `p26c/gates-restated` (based on main at `c4b4749`), the harness of `00a4912` (its later commits
  `34acff3`, `3893f4b` change a lint and mark a case without stable features "not judged"
  instead of failed, read the same way from the run's output), 9 902 s, Apple M4 Pro, release
  build, the machine shared with other builds. On calibration-rs 1.1.0: branch `p25b/image-blur`
  at `f8b1f05` (G25.2, 7 992 s; G25.3, 4 327 s, run alongside). The first run (at `0b0b12e`,
  before the review) is superseded; its numbers are quoted where they explain a change.

## Procedure

```bash
cargo test --release -p etendue-cli --test g25_2_blur -- --ignored --nocapture --test-threads 1
cargo test --release -p etendue-cli --test g25_3_detector -- --ignored --nocapture --test-threads 1
```

`crates/etendue-cli/tests/g25_2_blur.rs`, `g25_3_detector.rs`, `tests/g25/bench.rs` and
`tests/g25/detect.rs`:

- **The scene**: a planar print 0.55 m in front of a 12 mm f/2.8 lens (`m_p = 1`) on 5 µm pixels,
  480×400, the print turned 20° about its vertical so the blur varies across it; the sensor tilted
  0°, 5° or 15° about x; focused before or beyond the print so the print's centre has a defocus σ
  of 0.5, 1, 2 or 4 px; a Gaussian of 0.3 px (Airy at 550 nm and f/2.8, about). The prints: a
  plain ring grid on a hexagonal lattice (calibration-rs
  `TargetSpec::ringgrid_plain(Hex, 0.012, 5, 7, 0.0048, 0.0024)`; on the rectangular lattice of
  the first run calibration-rs 1.1.0 found nothing in 12 of the 24 cases, all six at 15°), a coded
  ring grid (`TargetSpec::ringgrid(0.012, 7, 7, 0.0072, 0.0048, 0.001728)`), a chessboard (6×8
  inner corners, 8 mm squares); paper 0.8, ink 0.03, linear.
- **The exact image** (`blur::reference::Planar`, feature `blur-reference`): the print's radiance
  integrated over each pixel (16×16 nodes per pixel, 3×3 N-rooks points per node), then the pupil
  and the Gaussian sampled by 65 536 points (8 192 Halton points under the square's 8 symmetries),
  each pupil point a homography of the sharp image, each source's light normalised by its own
  mean Lambertian pupil weight. Its convergence is below.
- **The production image**: the same print over the frame and a margin around it (2.5 σ_max +
  5 σ_g + 8 px, checked to hold every kernel's reach), integrated over each sub-pixel at 1×, 2×
  and 4×, the PSF field of `BlurCamera::with_margin` over the print's plane (Lambertian pupil
  weighting), `BlurOperator::apply_with_margin` with the defaults (node spacing 1 sub-pixel,
  levels where the blur spans 4 samples), the frame cut out.
- **The images** are compared over the pixels whose field σ is 0.5–4 px, the whole frame
  (borders included; at the first run a 10 px border was left out), as a fraction of the contrast
  (paper − ink); also over every pixel, whatever its σ.
- **The detector**: calibration-rs 1.1.0 `detect_target` on 8-bit images, blur measurement on
  (`measure_blur`; the ring grids with photometric centres). Each image is detected at 32 offsets
  across one DN before the rounding; a feature's centre and PSF are the **medians** over the
  offsets that found it, and an image's detection set the features found at 16 offsets or more.
- **Per case and supersampling (2× and 4×), four tables**:
  - **(i)** the gate's criteria as approved, with that statistic;
  - **(ii)** the same without the exact image's *unstable* features (a coordinate's centres over
    the 32 offsets split at their largest gap into two groups of at least 10 % each, the gap wider
    than 0.002 px and than 4 times the larger group's robust SD, 1.4826·MAD) and *marginal* ones
    (found at 25–75 % of the offsets), with their counts; no verdict;
  - **(iii)** the centre differences fitted as a translation and an affine map about the centres'
    mean (`d ≈ t + A (x − x̄)`): |t|, the residual's RMS and largest, beside the detector's floor,
    the same numbers for the exact image against itself with uniform noise of the production
    image's RMS difference (over every pixel) added, two seeds; no verdict.
- **(iv) the restated criteria** (`restated` in each case's line; a per-target summary line,
  `G25.2 <target> at 4×: …`): (a)–(d) as restated last, from the same detections as (ii) and
  (iii); the floor's fit over the same stable features and the residual's ratio to it, printed
  and not gated; the test asserts (a)–(d) and the image criterion on the judged cases.
- **G25.3**: the exact images (no Gaussian) of each print, untilted, focused beyond it, at σ 0.5,
  0.75, 1, 1.5, 2, 3 and 4 px; per feature `k = √(σ_det² − 1/12) / σ_model`, `σ_det` the detector's
  `√(tr Σ/2)` (which holds the pixel's 1/12) and `σ_model` the field's at the feature. Beside it,
  for the boards, k on the defocus term only at Gaussians of 0, 0.3 and 0.6 px, and those tables
  tested on held-out conditions (below).

## G25.2 restated again (2026-12-13, calibration-rs 1.2.0): (b) absolute, (d) 5 %

The first restatement's run (the next section) judged again: (b) the residual RMS ≤ 0.01 px,
(d) the median σ within 5 %, (a), (c), the image criterion and the not-judged cases unchanged.
Counts are of cases; the worst values over a target's judged cases.

| target | scale | image criterion passes | judged | (a) | (b) | (c) | (d) | pass | worst \|t\| | worst residual RMS | worst median σ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| plain ring grid (hex) | 2× | 9 | 24 | 24 | 24 | 24 | 24 | 9 | 0.0018 px | 0.0022 px | 2.37 % |
| coded ring grid | 2× | 6 | 20 | 20 | 20 | 18 | 20 | 6 | 0.0050 px | 0.0038 px | 0.60 % |
| chessboard | 2× | 10 | 24 | 24 | 24 | 24 | 24 | 10 | 0.0029 px | 0.0066 px | 1.05 % |
| plain ring grid (hex) | **4×** | 24 | 24 | 24 | 24 | 24 | 24 | **24** | 0.0020 px | 0.0022 px | 3.64 % |
| coded ring grid | **4×** | 24 | 20 | 20 | 20 | 20 | 20 | **20** | 0.0040 px | 0.0055 px | 0.22 % |
| chessboard | **4×** | 24 | 24 | 24 | 24 | 24 | 24 | **24** | 0.0032 px | 0.0067 px | 0.19 % |

- **Every judged case passes at 4×**, the gate's scale. The 22 cases the first restatement failed
  had residuals of 0.0049 px or less (21 on (b)), and its one (d) failure is within 5 %.
- **The worst median σ: 3.64 %, plain ring grid, 15°, far, σ 1 px** (5 marginal rings
  excluded); the next worst are the same case at 2× (2.37 %) and the plain ring grid at 15°, far,
  σ 0.5 px (1.83 % at 4×); every other case is under 1.5 % at either scale.
- The largest residuals are at σ 4 px: 0.0067 px (chessboard, 15°, far), 0.0055 px (coded, 15°,
  near), 0.0022 px (plain, 5°, near).
- **At 2× the gate still fails** on the image criterion (47 of 72 cases), as before: the detector
  criteria pass there too but for (c) in two coded cases (5°, far and near, σ 1 px).
- The same four coded cases as before are not judged (every reference ring unstable).

## G25.2 restated (2026-12-13, calibration-rs 1.2.0; the first restatement, history)

The restated criteria at 4× (the gate's) and, for comparison, at 2×; the image criterion beside
them. Counts are of cases; the worst values over a target's judged cases.

| target | scale | image criterion passes | judged | (a) | (b) | (c) | (d) | restated pass | worst \|t\| | worst residual / floor | worst median σ |
|---|---|---|---|---|---|---|---|---|---|---|---|
| plain ring grid (hex) | 2× | 9 | 24 | 24 | 20 | 24 | 23 | 6 | 0.0018 px | 1.93 | 2.37 % |
| coded ring grid | 2× | 6 | 20 | 20 | 20 | 18 | 20 | 6 | 0.0050 px | 1.39 | 0.60 % |
| chessboard | 2× | 10 | 24 | 24 | 23 | 24 | 24 | 10 | 0.0029 px | 1.61 | 1.05 % |
| plain ring grid (hex) | **4×** | 24 | 24 | 24 | 14 | 24 | 23 | **13** | 0.0020 px | 2.84 | 3.64 % |
| coded ring grid | **4×** | 24 | 20 | 20 | 17 | 20 | 20 | **17** | 0.0040 px | 1.91 | 0.22 % |
| chessboard | **4×** | 24 | 24 | 24 | 16 | 24 | 24 | **16** | 0.0032 px | 1.89 | 0.19 % |

**The cases that fail the restated gate at 4×** (residual RMS / floor, px; "m" marginal features
excluded):

| target | tilt | side | σ | \|t\| | residual / floor | ratio | fails |
|---|---|---|---|---|---|---|---|
| plain | 0° | far | 4 | 0.0002 | 0.0012 / 0.0007 | 1.59 | (b) |
| plain | 0° | near | 1 | 0.0000 | 0.0001 / 0.0001 | 1.52 | (b) |
| plain | 5° | far | 0.5 | 0.0003 | 0.0002 / 0.0001 | 2.10 | (b); 4 m |
| plain | 5° | near | 0.5 | 0.0001 | 0.0002 / 0.0001 | 2.05 | (b); 4 m |
| plain | 5° | near | 4 | 0.0008 | 0.0022 / 0.0015 | 1.51 | (b); 1 m |
| plain | 15° | far | 0.5 | 0.0009 | 0.0016 / 0.0006 | 2.84 | (b); 2 unstable, 8 m |
| plain | 15° | far | 1 | 0.0002 | 0.0003 / 0.0004 | 0.92 | (d) 3.64 %; 5 m |
| plain | 15° | far | 2 | 0.0003 | 0.0008 / 0.0005 | 1.51 | (b); 1 m |
| plain | 15° | near | 0.5 | 0.0006 | 0.0011 / 0.0005 | 2.10 | (b); 2 m |
| plain | 15° | near | 1 | 0.0002 | 0.0004 / 0.0002 | 1.74 | (b); 8 m |
| plain | 15° | near | 4 | 0.0004 | 0.0015 / 0.0009 | 1.79 | (b); 1 m |
| coded | 0° | near | 0.5 | 0.0001 | 0.0001 / 0.0000 | 1.66 | (b); 1 m |
| coded | 5° | far | 1 | 0.0003 | 0.0004 / 0.0002 | 1.91 | (b); 3 m |
| coded | 5° | far | 2 | 0.0003 | 0.0006 / 0.0004 | 1.61 | (b); 1 m |
| chessboard | 0° | far | 0.5 | 0.0001 | 0.0008 / 0.0005 | 1.64 | (b) |
| chessboard | 0° | near | 0.5 | 0.0001 | 0.0010 / 0.0005 | 1.89 | (b) |
| chessboard | 5° | far | 0.5 | 0.0001 | 0.0012 / 0.0007 | 1.65 | (b); 1 unstable |
| chessboard | 5° | near | 0.5 | 0.0002 | 0.0011 / 0.0007 | 1.59 | (b) |
| chessboard | 5° | near | 1 | 0.0001 | 0.0008 / 0.0005 | 1.51 | (b); 1 unstable |
| chessboard | 15° | far | 0.5 | 0.0002 | 0.0015 / 0.0009 | 1.71 | (b) |
| chessboard | 15° | far | 2 | 0.0017 | 0.0049 / 0.0027 | 1.81 | (b) |
| chessboard | 15° | near | 2 | 0.0027 | 0.0046 / 0.0027 | 1.70 | (b) |

**Not judged** (no stable reference feature; their centres agree within 0.001 px by the original
statistic): coded, 0° far σ 0.5 (24 unstable, 1 marginal), 0° near σ 1 (24 unstable), 5° far
σ 0.5 (14 unstable, 3 marginal of 15 found), 5° near σ 0.5 (13 unstable, 1 marginal of 12 found).

- **(b) is a ratio to a floor that shrinks as the images agree.** The floor is the detector's
  response to noise of the production image's RMS difference; at 4× that difference is
  0.003–0.03 % of the contrast RMS, and at the sharpest sources the floor is 0.00005–0.0007 px. Every
  failure of (b) has a residual of 0.0049 px or less, and at 2×, where the images differ about
  three times more, (b) passes in 63 of 68 judged cases while the image criterion fails in 47.
- **The floor from two seeds** differs between its seeds by 12 % (median) and up to 55 % of their
  mean over the 72 cases; several ratios lie within that of 1.5 (1.51–1.66 in 11 of the 21 (b)
  failures).
- (a) holds everywhere (≤ 0.0040 px; the coded grid's 0.0040 px is over its stable rings, where
  (iii) below, over all of them, reads 0.0033 px); the chessboard's 15° translation along the tilt (an open
  item below) is 0.0017 and 0.0027 px at σ 2 px.
- The restatement leaves the 15° chessboard's sign-changing translation and the reference's own
  resolution (0.0010 px median, 0.0031 px largest per corner against 262 144 samples) as they were
  read below.

## G25.2 results (the original gate; calibration-rs 1.1.0)

On 1.2.0 the tables (i)–(iii) are the same to the printed digit, except the chessboard's worst σ
in (i) at 4× (0.62 %), the coded grid's residual RMS in (iii) at 2× (0.0039 px) and the image
maxima in their last digit.

Image differences, the largest over all 72 cases of a σ, over the pixels whose σ is 0.5–4 px
(the whole frame), % of the contrast (the gate's 4× in bold):

| supersampling | σ 0.5 px | σ 1 px | σ 2 px | σ 4 px | RMS, worst case | every pixel, any σ |
|---|---|---|---|---|---|---|
| 1 (pixel rate) | 6.0 | 5.5 | 6.0 | 5.4 | 0.63 | |
| 2 | **1.09** | 1.08 | 0.97 | 0.64 | 0.092 | 2.7 |
| **4 (the gate's, the replay's default)** | **0.31** | **0.28** | **0.25** | **0.28** | **0.027** | 0.58 |

**At 2× the image criterion fails** (1.09 % against 0.5 %, worst at the sharpest sources); at 4×
it passes in every case, over the whole frame (0.31 %; over every pixel whatever its σ, 0.58 %).
As a whole picture the production image is not shifted (least-squares shift ≤ 0.0008 px at both
scales). The replay's default is 4× (2× before the review's last round), at 1.60 s per 720×540 image
(below); a cell can ask for less (`supersample`).

Per target, **(i) the gate as approved**:

| target | scale | cases tested | pass | image max | sets identical | centres: worst / worst median / cases ≤ 0.005 px | σ, worst |
|---|---|---|---|---|---|---|---|
| plain ring grid (hex) | 2× | 24 | 8 | 0.79 % | 21 | 0.0116 / 0.0017 px / 21 | 3.66 % |
| coded ring grid | 2× | 24 | 4 | 1.09 % | 16 | 0.0141 / 0.0051 px / 18 | 2.98 % |
| chessboard | 2× | 24 | 4 | 1.08 % | 24 | 0.0265 / 0.0048 px / 8 | 2.72 % |
| plain ring grid (hex) | **4×** | 24 | **17** | 0.28 % | 20 | 0.0060 / 0.0018 px / 22 | 4.05 % |
| coded ring grid | **4×** | 24 | **13** | 0.31 % | 17 | 0.0163 / 0.0056 px / 18 | 2.61 % |
| chessboard | **4×** | 24 | **14** | 0.27 % | 24 | 0.0265 / 0.0050 px / 14 | 0.58 % |

**G25.2: FAIL at 4× on the detector criteria in 28 of 72 cases** (7 plain, 11 coded, 10
chessboard); the image criterion passes in all 72. All 72 cases are measured (both images yield
features in every one).

**(ii) Without the exact image's unstable and marginal features** (counts summed over the 24
cases of a target; no verdict):

| target | scale | unstable | marginal | sets identical | centres: worst / cases ≤ 0.005 px | σ, worst | cases meeting every detection criterion |
|---|---|---|---|---|---|---|---|
| plain ring grid (hex) | 2× | 5 | 43 | 24 | 0.0060 px / 22 | 3.66 % | 21 |
| coded ring grid | 2× | 77 | 40 | 22 | 0.0141 px / 18 | 2.98 % | 15 |
| chessboard | 2× | 3 | 0 | 24 | 0.0265 px / 8 | 2.72 % | 6 |
| plain ring grid (hex) | 4× | 5 | 43 | 24 | 0.0060 px / 22 | 4.05 % | 20 |
| coded ring grid | 4× | 77 | 40 | 24 | 0.0163 px / 18 | 2.61 % | 18 |
| chessboard | 4× | 3 | 0 | 24 | 0.0265 px / 14 | 0.58 % | 14 |

The sets' differences are all marginal features: without them the sets are identical in every
case at 4×. The coded grid's unstable features are whole cases (e.g. all 24 rings at 0°, far,
σ 0.5 px), where its centres take one of two values across the dithers in both images alike; their
centres agree within 0.0002 px there.

**(iii) The centre differences as a translation and an affine map**, beside the detector's floor
(the exact image with noise of the production image's RMS difference, two seeds); the largest
over a target's cases (no verdict):

| target | scale | translation | residual RMS | residual max | floor: translation | floor: residual RMS | floor: centre max |
|---|---|---|---|---|---|---|---|
| plain ring grid (hex) | 2× | 0.0018 | 0.0026 | 0.0100 | 0.0013 | 0.0024 | 0.0098 |
| coded ring grid | 2× | 0.0048 | 0.0038 | 0.0085 | 0.0068 | 0.0054 | 0.0200 |
| chessboard | 2× | 0.0029 | 0.0066 | 0.0198 | 0.0031 | 0.0224 | 0.157 |
| plain ring grid (hex) | 4× | 0.0020 | 0.0022 | 0.0056 | 0.0009 | 0.0016 | 0.0055 |
| coded ring grid | 4× | 0.0033 | 0.0061 | 0.0137 | 0.0042 | 0.0056 | 0.0203 |
| chessboard | 4× | 0.0032 | 0.0067 | 0.0196 | 0.0017 | 0.0059 | 0.0201 |

(px.) Where the detector criteria fail at 4×:

- **Chessboard**: all six cases at σ 4 px (worst corner 0.0098–0.0265 px; residual RMS 0.0040–0.0067
  px against a floor of 0.0030–0.0059 px), and 15° at σ 0.5 and 2 px on both sides (0.0053–0.019
  px). The tilted cases keep a translation along the tilt (y) that changes sign with the side of
  focus: −0.0016 and −0.0032 px focused beyond at σ 2 and 4 px, +0.0027 and +0.0029 px before
  (5°, σ 4: −0.0025 and +0.0015 px), against a floor's 0.0005 px; untilted it is ≤ 0.0005 px.
  The whole-picture shift is ≤ 0.0008 px. Its source is not settled (the probes of the first
  run's x shift, below, were untilted in the target's turn and uniformly filled).
- **Coded ring grid**: five of the eleven fail on a set difference of marginal rings alone; six on
  centres of 0.0056–0.0163 px (worst 15°, near, σ 4; two with a set difference too, one with σ
  2.61 % apart), where the floor's centres reach 0.020 px. The first run's
  0.44 px (15°, far, σ 2 px) was the border: the operator continued the scene beyond the frame
  with its edge pixels, and that case's top row was 40 % of the contrast off; with the margin the
  case is within 0.0075 px. The first run's other explanation (the coded detector answering the
  PSF's fine shape) is not supported once the border and the reference's rule are fixed: the
  untilted cases now agree within 0.0047 px.
- **Plain ring grid (hex)**: four cases fail on a set difference of marginal rings (one of them
  also on σ, 4.05 %), two on a centre (0.0060 px at 5°, near, σ 4; 0.0054 px at 15°, near, σ 2)
  and one on σ alone (2.08 %, 15°, far, σ 0.5). At 15° this lattice is found ring by ring at only
  part of the offsets (8 marginal rings of 17 at σ 0.5 px).

## The reference's convergence, and the tilted images' common shift

The first run's chessboard at σ 4 px showed a common shift between the two images on tilted
sensors: +0.0033 to +0.0038 px in x focused beyond the print, −0.0046 px before it. Which side was
wrong was decided without either image path, then by convergence:

- **Third moments.** The production kernel's centroid, covariance and third moments match the
  exact footprint (the optics' pupil traced, independently of both paths) to 10⁻⁵ px, 10⁻⁴ px² and
  0.002 px³ (of 0.04–19 px³), at 5° and 15°, both sides; the reference's sample set matches them
  too (to 7·10⁻⁵ px and 0.01 px³). Neither PSF is wrong to third order: the shift is in how the
  image is integrated, not in the PSF.
- **The reference's own rule.** Chessboard, sensor tilted 5°, focused beyond, σ 4 px, σ_g 0.3,
  pupil filled uniformly, production at 4× drawn at the finest level; the mean over 48 corners of
  production − reference:

  | reference rule | samples | mean shift (x, y), px | median / largest per corner, px |
  |---|---|---|---|
  | antithetic pairs (the first run's) | 16 384 | (+0.0043, −0.0005) | 0.0048 / 0.0092 |
  | antithetic, the same points turned 90° | 16 384 | (−0.0047, −0.0003), from the two references' difference | |
  | antithetic | 65 536 | (+0.0004, +0.0000) | 0.0012 / 0.0034 |
  | antithetic, turned 90° | 65 536 | (−0.0017, −0.0002) | 0.0017 / 0.0050 |
  | antithetic | 262 144 | (+0.0002, −0.0002) | 0.0008 / 0.0023 |
  | the square's 8 symmetries | 16 384 | (+0.0000, −0.0008) | 0.0014 / 0.0043 |
  | the square's 8 symmetries (this run's) | 65 536 | (+0.0000, −0.0005) | 0.0009 / 0.0037 |

  Turning the reference's sample set by a quarter turn moved its corners by about 0.009 px at
  16 384 samples: the antithetic rule's anisotropy (its second moments not exactly isotropic)
  shifts a tilted image along the tilt. The shift falls as the samples grow and the production
  image stays within 0.0002 px of the 262 144-sample reference. **The reference was the wrong
  side**; its rule now takes each point under the square's 8 symmetries (odd moments zero, second
  moments isotropic exactly) at 65 536 samples. Against 262 144 antithetic samples that rule is
  within 0.0010 px (median) and 0.0031 px (largest) per corner: the reference's own resolution, to
  be read beside the 0.005 px criterion.

## G25.3 results

**As approved** (`k = √(σ_det² − 1/12) / σ_model`, untilted, focused beyond the print, no
Gaussian), the mean over the features (their SD in parentheses):

| σ_model (px) | plain ring grid (hex) | coded ring grid | chessboard | PuzzleBoard |
|---|---|---|---|---|
| 0.5 | 1.069 (0.003) | 1.066 (0.004) | 1.046 (0.023) | 1.058 (0.017) |
| 0.75 | 1.078 (0.003) | 1.076 (0.004) | 1.073 (0.008) | 1.078 (0.005) |
| 1 | 1.089 (0.005) | 1.092 (0.005) | 1.085 (0.002) | 1.088 (0.002) |
| 1.5 | 1.123 (0.003) | 1.123 (0.005) | 1.094 (0.001) | 1.100 (0.001) |
| 2 | 1.173 (0.001) | 1.117 (0.002) | 1.102 (0.001) | 1.110 (0.002) |
| 3 | 1.239 (0.001) | 1.186 (0.003) | 1.105 (0.001) | 1.123 (0.004) |
| 4 | 1.192 (0.004) | 1.366 (0.020) | 1.121 (0.003) | 1.191 (0.013) |
| mean, range | 1.138, 1.069–1.239 | 1.147, 1.066–1.366 | 1.089, 1.046–1.121 | 1.107, 1.058–1.191 |

**G25.3: not a constant** within ±0.02 for any kind (the verdict of the first run, with the plain
grid now on a hexagonal lattice). Within one σ the spread over the features is small (SD ≤ 0.023),
so k is a function of σ and of the target kind, not noise. For the ring grids it depends on the
ring geometry (k only, as asked: no table is fitted for them).

**k on the defocus term only**, `σ_det² = k(σ_def)² σ_def² + σ_g² + 1/12`, boards, untilted, far
side (at σ_g = 0 this is the table above):

| σ_def (px) | chessboard σ_g 0 | 0.3 | 0.6 | PuzzleBoard σ_g 0 | 0.3 | 0.6 |
|---|---|---|---|---|---|---|
| 0.5 | 1.046 | 1.042 | 1.023 | 1.058 | 1.046 | 1.026 |
| 0.75 | 1.073 | 1.064 | 1.044 | 1.078 | 1.067 | 1.046 |
| 1 | 1.085 | 1.077 | 1.060 | 1.088 | 1.080 | 1.063 |
| 1.5 | 1.094 | 1.090 | 1.079 | 1.100 | 1.095 | 1.085 |
| 2 | 1.102 | 1.099 | 1.092 | 1.110 | 1.108 | 1.101 |
| 3 | 1.105 | 1.104 | 1.101 | 1.123 | 1.121 | 1.118 |
| 4 | 1.121 | 1.120 | 1.119 | 1.191 | not detected | not detected |

**Held out** (σ off the tables' grid, σ_g between theirs, tilted, both sides): σ_det predicted
from the table (linear in σ_def and σ_g, held at the ends), relative error per feature (mean,
RMS, largest); beside it the prediction with k = 1:

| target | tilt | side | σ | σ_g | features | table: mean / RMS / max | k = 1: mean / RMS / max |
|---|---|---|---|---|---|---|---|
| chessboard | 0° | near | 1.25 | 0.15 | 48 | −0.15 / 0.16 / 0.30 % | −7.7 / 7.7 / 7.9 % |
| chessboard | 0° | near | 2.5 | 0.45 | 48 | −0.55 / 0.56 / 0.73 % | −9.2 / 9.2 / 9.4 % |
| chessboard | 5° | far | 0.9 | 0.5 | 48 | −0.02 / 0.10 / 0.34 % | −3.8 / 4.5 / 7.2 % |
| chessboard | 5° | near | 1.75 | 0 | 48 | 0.01 / 0.19 / 0.50 % | −8.5 / 8.6 / 9.7 % |
| chessboard | 5° | far | 3.5 | 0.2 | 48 | 0.02 / 0.41 / 0.96 % | −10.0 / 10.0 / 11.4 % |
| chessboard | 15° | far | 1.25 | 0.35 | 45 | −0.86 / 2.7 / 7.4 % | −6.7 / 7.0 / 9.3 % |
| chessboard | 15° | near | 2.5 | 0.1 | 45 | −0.21 / 2.9 / 15.2 % | −8.4 / 8.7 / 16.7 % |
| chessboard | 15° | far | 3.0 | 0.5 | 44 | 1.4 / 4.4 / 16.6 % | −7.0 / 8.0 / 10.8 % |
| PuzzleBoard | 0° | near | 1.25 | 0.15 | 80 | −0.16 / 0.18 / 0.35 % | −8.0 / 8.0 / 8.4 % |
| PuzzleBoard | 0° | near | 2.5 | 0.45 | 80 | 0.05 / 0.33 / 0.89 % | −9.7 / 9.7 / 10.5 % |
| PuzzleBoard | 5° | far | 0.9 | 0.5 | 80 | −0.01 / 0.31 / 0.71 % | −4.0 / 4.9 / 8.2 % |
| PuzzleBoard | 5° | near | 1.75 | 0 | 80 | 0.09 / 0.39 / 1.2 % | −9.0 / 9.0 / 10.5 % |
| PuzzleBoard | 5° | far | 3.5 | 0.2 | 67 | −0.86 / 1.6 / 5.6 % | −12.2 / 12.3 / 17.0 % |
| PuzzleBoard | 15° | far | 1.25 | 0.35 | 80 | −0.29 / 2.1 / 5.8 % | −7.3 / 7.7 / 13.1 % |
| PuzzleBoard | 15° | near | 2.5 | 0.1 | 63 | −0.35 / 5.3 / 15.3 % | −8.7 / 9.2 / 15.4 % |
| PuzzleBoard | 15° | far | 3.0 | 0.5 | 0 | not detected | |

Up to 5° the table predicts the detector's σ within 0.6 % RMS (1.6 % on the PuzzleBoard at σ 3.5
px, near the end of its detection), where k = 1 is 4–12 % low. At 15° the mean stays within 1.4 %
but single features are off by up to 15–17 %, and the RMS is 2–5 %: there the PSF is strongly
anisotropic and varies across a feature's support, which a σ-only table does not describe.

**Not wired in.** The replay cell's `detector_ratio` stays one number (default 1); nothing in the
cell or the report uses these tables. Carrying them (or a target kind's name to look one up)
waits for PR 2's blur fit and the owner's decision.

## The pixel aperture, determinism, blur off, time per image

- **The pixel's 1/12 is the box remap's**, not the operator's: the box remap of a render at
  supersampling `s` integrates the scene with a variance of `1/12 + 1/(6s²)` px², averaged over
  the sampling phase (`blur::input` test `the_box_remap_supplies_the_pixel_aperture`, impulse
  responses at 64 phases, s = 1, 2, 4, within 2·10⁻⁴ px²); the operator's kernels have exactly
  the PSF's covariance (Keys cubic splatting, `blur::kernel` tests to 10⁻¹²).
- **Determinism**: the operator scatters in fixed bands of 16 sub-pixel rows, merged in band
  order, so the bytes do not depend on the thread count (`blur::operator` test
  `the_result_does_not_depend_on_the_thread_count`, 1, 2, 3, 8 and 13 threads at 1× and 2×); its
  transcendentals are `libm`'s.
- **Blur off**: a document without `blur` renders through the box remap, byte for byte: P25b
  refactored `remap_image_box`, and `crates/etendue-synth/tests/box_remap.rs` checks it bit for bit
  against its body at main (`e2e61ce`, copied into the test) on random images, irregular LUTs with
  holes, both pixel-centre conventions, taps 1–4. The photometric document omits an empty `blur`;
  a version 1 cell reads as before.
- **Time per image** (not a gate, target 0.3–1 s at 720×540; `cargo test --release -p etendue-cli
  --test g25_time -- --ignored --nocapture`, 12 threads, a plane turned 20° behind a sensor tilted
  5°, σ up to 3.6 px), at `208db3d` against the first run's (`0b0b12e`): the field 0.03 s (0.03);
  the operator **0.20 s** at pixel rate (0.30), **0.53 s at 2×** (3.45) and **1.60 s at 4×, the
  replay's default** (8.90). The review's changes: one kernel per pixel for its s² sub-pixels, a grey image
  blurred once instead of in three channels, the reach from the disc's true extent, bands merged as
  they complete. In G25.6 the blur of a 1280×1024 image at 2× went from 12.9 s to 2.9 s (machine
  shared both times).
- **An observation on G24.4** (its text unchanged): a blurred replay of `kuka_1` (the cell's
  `blur` on, 2×, at `44e56f2`) closes at a reprojection RMS of **0.1016 px** (the real run's
  0.1523 px), hand-eye 0.0829 mm and 0.0014°; the sharp replay's closure is 0.0977 px. Against
  G24.4's closure criterion (≤ 0.1 px, set for sharp images) the blurred replay is 0.0016 px over.
  It took 7 min 48 s against 1 min 36 s without the blur (the Blender render at 2× included),
  before the operator's speed-up above. At the default 4× (`6a9dfc8`) it closes at **0.1057 px**,
  hand-eye 0.0879 mm and 0.0016°, all 14 280 features detected (detection RMS 0.1060 px), in
  17 min 22 s (the Blender render at 4× included).
