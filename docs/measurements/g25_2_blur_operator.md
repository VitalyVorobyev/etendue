# G25.2, G25.3: the blur operator against the exact image; the detector's blur constant

- **Gate G25.2** (P25b), thresholds set by the owner before measuring: the production blur against
  the exact (pupil-sampled) image of a planar target, for plain and coded ring grids and a
  chessboard, sensor tilts 0°, 5° and 15°, both sides of focus, σ 0.5–4 px: the images differ by
  **less than 0.5 % of the contrast**; the detector's σ **within 2 %**; centres **within
  0.005 px**; **identical detection sets**.
- **Gate G25.3**: `k = σ_det / σ_model` per target kind, its mean and spread over σ; a constant if
  stable within **±0.02**, otherwise the curve and a proposal for carrying it.
- **Result.** **G25.2: FAIL on the detector criteria, the image criterion passes in every case.**
  The production images are within **0.27 % of the contrast** of the exact ones in all 72 cases
  (0.027 % RMS at worst) at the gate's 4× supersampling, and as a whole picture they are not
  shifted (least-squares shift ≤ 0.0011 px). What calibration-rs's detectors make of them passes
  for the plain ring grid wherever it detects (12 of 24 cases; it finds nothing in the other 12,
  most of them at 15°), and fails for the chessboard in 12 of 24 cases (centres up to 0.030 px,
  median per case ≤ 0.0046 px) and for the coded ring grid in 21 of 24 (centres up to 0.44 px,
  detection sets differing in 12, σ up to 3.15 % apart). The detectors move centres by up to
  0.016 px when ±0.02 % of the contrast of noise is added to the exact image: the 0.005 px
  criterion is at or below their own floor in those cases. Measured values below; the gate is
  not relaxed. **G25.3: not a constant** for any target kind (k from 1.05–1.07 at σ 0.5 px to
  1.12–1.37 at 4 px); the curves and a proposal below.
- Measured 2026-12-12 on branch `p25b/image-blur` at `0b0b12e`, calibration-rs 1.1.0, Apple M4
  Pro, release build, 5 302 s for both gates.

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
- **Per case and supersampling (2× and 4×), three tables**:
  - **(i)** the gate's criteria as approved, with that statistic;
  - **(ii)** the same without the exact image's *unstable* features (a coordinate's centres over
    the 32 offsets split at their largest gap into two groups of at least 10 % each, the gap wider
    than 0.002 px and than 4 times the larger group's robust SD, 1.4826·MAD) and *marginal* ones
    (found at 25–75 % of the offsets), with their counts; no verdict;
  - **(iii)** the centre differences fitted as a translation and an affine map about the centres'
    mean (`d ≈ t + A (x − x̄)`): |t|, the residual's RMS and largest, beside the detector's floor,
    the same numbers for the exact image against itself with uniform noise of the production
    image's RMS difference (over every pixel) added, two seeds; no verdict.
- **G25.3**: the exact images (no Gaussian) of each print, untilted, focused beyond it, at σ 0.5,
  0.75, 1, 1.5, 2, 3 and 4 px; per feature `k = √(σ_det² − 1/12) / σ_model`, `σ_det` the detector's
  `√(tr Σ/2)` (which holds the pixel's 1/12) and `σ_model` the field's at the feature. Beside it,
  for the boards, k on the defocus term only at Gaussians of 0, 0.3 and 0.6 px, and those tables
  tested on held-out conditions (below).

## G25.2 results

Image differences, the largest over all cases of a σ (% of the contrast; the gate's 4× in bold):

| supersampling | σ 0.5 px | σ 1 px | σ 2 px | σ 4 px | RMS, worst case |
|---|---|---|---|---|---|
| 1 (pixel rate) | 6.0 | 5.5 | 5.7 | 5.4 | 0.64 |
| 2 (the replay's) | 1.08 | 1.09 | 0.98 | 0.63 | 0.096 |
| **4 (the gate's)** | **≤ 0.27 over all σ** | | | | **0.027** |

At 2× the operator is 0.6–1.1 % of the contrast off, worst at the sharpest sources: it meets the
0.5 % image criterion at 4× only. The replay's default stays 2× for its time (below), with that
error; a cell can ask for 4 (`supersample`).

Per target, the 4× images:

| target | cases tested | pass | image max | centres: worst / worst median / cases ≤ 0.005 px | σ, worst | sets identical | detector floor, worst |
|---|---|---|---|---|---|---|---|
| plain ring grid | 12 of 24 | 12 | 0.23 % | 0.0032 / 0.0011 px / 12 | 0.80 % | 12 | 0.0026 px |
| coded ring grid | 24 | 3 | 0.26 % | 0.44 / 0.018 px / 3 | 3.15 % | 12 | 0.016 px |
| chessboard | 24 | 12 | 0.27 % | 0.030 / 0.0046 px / 12 | 0.33 % | 24 | 0.0092 px |

- **The plain ring grid** is not detected at 15° at all, nor in four cases at 5° (σ 0.5 and 1 far,
  1 and 4 near), in either image: those 12 cases measure nothing. Where it is, every criterion
  passes (centres ≤ 0.0032 px).
- **The chessboard**: at σ 4 px all six cases fail with 9–22 of 48 corners beyond 0.005 px
  (worst 0.009–0.018 px, median 0.0023–0.0046 px), where the detector's floor is 0.0036–0.0072 px;
  at σ 0.5–1 px four tilted cases fail on a single corner each (worst 0.030 px, 5°, σ 0.5 px), and
  at 15°, σ 2 px, on 8 and 6 corners (worst 0.013 and 0.017 px); the medians of all these cases
  are within 0.0019 px. Sets identical and σ within 0.33 % everywhere.
- **The coded ring grid**: untilted, 0.0011–0.0041 px at σ 0.5–1 far and 4 far; elsewhere
  0.007–0.13 px at 0°, and 0.011–0.44 px at 5° and 15°, with detection sets that differ by one to
  three rings and σ up to 3.15 % apart. At 0°, σ 0.5 px near, every ring moves by 0.012 px the same
  way (+0.0085, +0.0079) while the images agree to 0.15 % and are not shifted (3·10⁻⁵ px), and its
  floor there is 0.0001 px: the detector answers this particular difference, not noise. That case
  was taken further: refining the production image (8× supersampling, nodes every 0.25 sub-pixel,
  image difference down to 0.047 %) leaves the 0.012 px; drawing both with a uniformly filled
  pupil leaves 0.011 px; halfway between the two images the centres move half as far. The coded
  detector's centre depends on the PSF's fine shape at a level the image metric does not see.

So the operator reproduces the exact image to the gate's image criterion everywhere, and a
chessboard's or a plain ring grid's features through calibration-rs within 0.005 px where the
detector's own repeatability allows it; the coded ring grid's detector does not resolve the gate.

## G25.3 results

`k = √(σ_det² − 1/12) / σ_model`, mean over the features (their SD in parentheses):

| σ_model (px) | plain ring grid | coded ring grid | chessboard | PuzzleBoard |
|---|---|---|---|---|
| 0.5 | 1.073 (0.003) | 1.070 (0.004) | 1.051 (0.022) | 1.061 (0.016) |
| 0.75 | 1.082 (0.004) | 1.078 (0.004) | 1.076 (0.007) | 1.080 (0.005) |
| 1 | 1.102 (0.004) | 1.094 (0.005) | 1.087 (0.001) | 1.090 (0.002) |
| 1.5 | 1.140 (0.004) | 1.125 (0.004) | 1.096 (0.0004) | 1.101 (0.001) |
| 2 | 1.253 (0.006) | 1.118 (0.001) | 1.104 (0.0003) | 1.112 (0.002) |
| 3 | 1.207 (0.003) | 1.187 (0.003) | 1.107 (0.0004) | 1.124 (0.004) |
| 4 | 1.140 (0.017) | 1.367 (0.020) | 1.123 (0.003) | 1.190 (0.012) |
| mean, range | 1.143, 1.073–1.253 | 1.148, 1.070–1.367 | 1.092, 1.051–1.123 | 1.108, 1.061–1.190 |

Not a constant within ±0.02 for any kind. Within one σ the spread over the features is small
(SD ≤ 0.02), so k is a function of σ and of the target kind, not noise. For the board detectors it
rises smoothly, about 1.05 → 1.12 (chessboard) and 1.06 → 1.19 (PuzzleBoard) over σ 0.5–4 px; for
the ring grids it is not monotonic (the plain grid peaks at σ 2 px, the coded rises steeply at
4 px), so it depends on the ring geometry too.

**Proposal.** Carry k as a per-target-kind table over σ_model, interpolated linearly in σ and held
at its ends: `σ_det² = k(σ)² σ_model² + 1/12` wherever etendue predicts what the detector will
measure (the replay's `cameras[].blur` report and the per-camera fit from a real run in PR 2),
measured by this gate for the boards and per ring geometry for ring grids (the table above for
these two). The replay cell's `detector_ratio` stays a single number in this PR (default 1); it
would become that table, or a target kind's name to look it up, when PR 2 fits the blur.

## The pixel aperture, determinism, blur off, time per image

- **The pixel's 1/12 is the box remap's**, not the operator's: the box remap of a render at
  supersampling `s` integrates the scene with a variance of `1/12 + 1/(6s²)` px², averaged over
  the sampling phase (`blur::input` test `the_box_remap_supplies_the_pixel_aperture`, impulse
  responses at 64 phases, s = 1, 2, 4, within 2·10⁻⁴ px²); the operator's kernels have exactly
  the PSF's covariance (Keys cubic splatting, `blur::kernel` tests to 10⁻¹²).
- **Determinism**: the operator scatters in fixed bands of 16 source rows, so the bytes do not
  depend on the thread count (`blur::operator` test
  `the_result_does_not_depend_on_the_thread_count`).
- **Blur off**: a document without `blur` renders through the unchanged box remap, byte for byte
  (`remap_image_box` against main's at random images, irregular LUTs with holes, both pixel-centre
  conventions, taps 1–4; the photometric document omits an empty `blur`, a version 1 cell reads as
  before).
- **Time per image** (not a gate, target 0.3–1 s at 720×540; `cargo test --release -p etendue-cli
  --test g25_time -- --ignored --nocapture`, 12 threads, a plane turned 20° behind a sensor tilted
  5°, σ up to 3.6 px): the field 0.03 s; the operator 0.30 s at pixel rate, **3.4 s at the
  replay's 2×** and 8.9 s at 4×. The 2× time is over the target: the levels at 4 samples (needed
  for the 0.5 % image criterion; at 2.5 samples the error was 0.53 % at σ 2.7 px) draw every source
  with σ under 2 px at the sub-pixels. A replay of `kuka_1` (30 images, 1928×1208, 2×) took 7 min
  40 s with the blur against 1 min 36 s without, the Blender render at 2× included.
