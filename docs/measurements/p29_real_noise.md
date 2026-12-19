# P29 step 1c: real pixel noise, measured (`etendue real noise`)

**The question.** Does the sensor model the station renders use give the real cameras' pixel noise
at a given grey level? The records held one figure ("1.7–3.0 DN real", `g25_5_real_blur.md`, no
method stated), and the station's sensor is a template from another project, not a measurement:
an IMX287 (full well 33 000 e⁻, read noise 3.1 e⁻, 0.124 DN/e⁻ at 12 bits) read out at 8 bits,
so **K = 0.00776 DN/e⁻** at 8 bits, black level 2 DN; target frames 20 ms at gain 1, laser frames
90 µs at gain 4 (`station_design.md`, "The set-up").

**Verdict.**
- **The template is too quiet** on both real rigs, at every level of their target frames, and the
  rendered station frames carry the template's noise: they are as much too quiet.
  - six-camera rig (`rig6_coded`, `rig6_plain`): real σ 0.99 / 1.55 / 2.09 DN at 30 / 80 / 150 DN,
    the template's 0.54 / 0.84 / 1.13: **1.8× in σ** (1.7–1.9 over 3 to 170 DN, every camera);
  - three-camera rig (`rig3_ringgrid`): real 1.86 / 2.88 / 3.89 DN: **3.4× in σ** (3.2–3.6 over
    6 to 220 DN).
- **What matches.** Six-camera: K = 0.028 DN/e⁻ at 8 bits (3.6× the template's), read noise
  0.21 DN (7.5 e⁻ at that gain), black level 0 DN (the camera clips at code 0). Three-camera:
  K = 0.097 DN/e⁻ (12.6×), read noise 0.80 DN (8 e⁻), black level about 2 DN (not observable:
  assumed from the frames' floor), and a ceiling at **code 252**, not 255. To keep the rendered
  levels, the exposure goes down by the same factor as K goes up (×0.28 and ×0.08): the real
  cameras convert about 3.6× (12.6×) fewer electrons into each DN than the template's photometry
  says. With these values the same estimator reads the template's frames within 0.96–1.05 of the
  real ones at every level (closure, below).
- **Laser frames: not resolved.** The real ones clip at 0 (95 % of their pixels at code 0) and
  have no flat lit area above 7 DN. At 3–7 DN they read 1.5–1.8× the template's laser frame;
  their slope is about 3.4× the target frames' (gain 4 would be 4×), but it is read from clipped
  data (below).
- **The renders' noise is not white.** Their single-pixel noise is the template's (median ratio
  1.01–1.04), and their whiteness is 0.63–0.80 where real frames read 0.97–1.01: rendered frames
  hold noise correlated across pixels (Monte Carlo noise passed through the blur and the remap, by
  the look of it) that real frames do not have, and which this estimator under-reads. At the
  scale of one pixel the renders are quieter than the real frames, not noisier.

## The estimator

`etendue real noise <dataset>` (`crates/etendue-cli/src/real/noise/`), on single 8-bit frames,
per camera in its region of the frames (`roi_xywh`: the six-camera frames are 4320×540, six
720×540 cameras side by side), target frames and laser frames separately (laser frames: the
manifest's `laser_images`, else a capture's `laser_<k>.png` beside each `target_<k>.png`):

- **Residual**: Immerkær's operator `[1 −2 1; −2 4 −2; 1 −2 1]/6` at every flat pixel. It removes
  planes and quadrics (illumination gradients), and its weights' squares sum to 1, so on white
  noise its variance is the noise's.
- **Flat pixels**: the gradient of the image smoothed by a 9-tap binomial (σ = √2 px) under
  max(0.5 DN/px, 1 % of the level per px) everywhere in the 5×5 neighbourhood, and no clipped code
  (at the floor or the ceiling) in the 3×3 neighbourhood.
- **Bins** by the pixel's level (5-tap binomial, σ = 1 px), about four per doubling; per bin the
  residuals' variance clipped at 4 σ (corrected for the clipping); a bin with under 1000 pixels,
  or within 3 σ of the floor or the ceiling, is dropped.
- **The law** `var = a + b·(level − black)` by weighted least squares (each bin's standard error,
  the neighbouring residuals' overlap allowed for: `n / 3.78` independent pixels). The sensor it
  implies: K = b DN/e⁻, read noise √(a − 1/12) DN, the electrons at the ceiling. PRNU (∝ level²)
  is not fitted; a single frame holds temporal and fixed-pattern noise alike.
- **Codes**: the floor (the lowest code with 0.1 % of the pixels), the ceiling (the code saturated
  pixels pile up at, found from the histogram: the three-camera rig clips at 252), percentiles,
  the share saturated. The black level is given (`--black-level`), else the laser frames' floor,
  else the target frames'.
- **Whiteness** per bin: the residual's variance over that of the horizontal second difference two
  pixels wide (`x[i−2] − 2x[i] + x[i+2]`, variance 6σ² on white noise, weighted to lower
  frequencies). 1 on white noise; well under 1 on noise smoothed across pixels.
- **Against a model** (`--sensor <photometric.json>`): the document's sensor (gain, read noise,
  dark current over the exposure, black level, bits, PRNU; its laser frames' gain) applied by
  etendue-synth's `SensorModel` to noise-free 128×128 tiles at each bin's level, with a ramp of
  1 DN across each tile so rounding is spread as on smooth image areas, and measured by the same
  estimator: each real bin against the model's σ at its level.

## Validation (committed: `real::noise::tests`)

On etendue's sensor model (shot, read, dark noise, rounding to 8 bits) with known values:

| test | content | what it shows |
|---|---|---|
| `a_flat_staircase_recovers_the_law` | flat tiles at 24 levels, K = 0.033 DN/e⁻, read 6 e⁻, black 1 DN | every bin within its statistics (worst excess over 3 standard errors < 1 %), K within 3 % (−0.8 %), read noise within 25 % (6.09 against 6 e⁻) |
| `the_station_template_is_measured_low_where_rounding_hides` | the station template (K = 0.00776, 3.1 e⁻, black 2) | above σ 0.6 DN within statistics; where σ < 0.4 DN the estimator reads 3–14 % low: neighbours round alike and the operator cancels part of rounding's 1/12 |
| `a_blurred_ring_grid_biases_the_estimate_little` | ring grid (pitch 32 px, annuli 6–10 px at 15 % of the paper), lit 12 → 150 DN down the frame, blurred σ 1 and 2.5 px, K = 0.033 | every bin within 3 % beyond its statistics; K +2.8 % (blur 1 px) and +1.7 % (2.5 px); **the intercept a is not recovered** (0.076 and 0.082 against 0.123 DN²): read noise from a textured image is not reliable |
| `noise_smoothed_across_pixels_is_not_white` | white noise, then smoothed by [1 2 1]/4 in x | whiteness 1.00 on white noise (within 2 %), 0.30 on the smoothed noise, where the operator reads 0.46 DN for a true 0.89 |

The station template's bins under the estimator (σ, DN; its law in brackets): 0.29 (0.31) at
3.3 DN, 0.36 (0.37) at 9, 0.56 (0.56) at 31, 0.81 (0.80) at 74, 1.11 (1.10) at 148.

## Real frames

Six-camera rig, 20 poses each (target frames, and laser frames at 90 µs, gain 4); three-camera
rig, 8 poses (target frames only). Black level from the laser frames' floor (0 DN) for the
six-camera rig, from the target frames' floor (2 DN) for the three-camera rig.

| | `rig6_coded` | `rig6_plain` | `rig3_ringgrid` |
|---|---|---|---|
| target frames: p1 / p50 / p99, DN | 12 / 52 / 154 | 13 / 50 / 136 | 5 / 100 / 252 |
| saturated (at the ceiling) | 0.00 % (255) | 0.00 % (255) | 15.5 % (**252**; 13–17 % per camera) |
| σ at 30 / 80 / 150 DN, pooled | 0.99 / 1.55 / 2.09 | 0.98 / 1.53 / 2.07 (150 extrapolated) | 1.86 / 2.88 / 3.89 |
| σ at 30 / 80 / 150 DN, per camera | 0.98–1.01 / 1.53–1.58 / 2.07–2.13 | 0.97–1.01 / 1.52–1.57 / 2.05–2.11 | 1.84–1.87 / 2.86–2.90 / 3.86–3.91 |
| a, DN² (pooled ± se) | 0.128 ± 0.002 | 0.136 ± 0.002 | 0.727 ± 0.009 |
| b = K, DN/e⁻ (pooled; per camera) | 0.0284 (0.0279–0.0293) | 0.0277 (0.0273–0.0288) | 0.0974 (0.0961–0.0980) |
| χ²/dof (per camera; pooled) | 1.0–2.0; 5.1 | 1.0–1.9; 2.9 | 1.0–1.9; 1.8 |
| levels fitted, DN | 3–167 | 3–122 | 6–220 |
| read noise | 0.21 DN = 7.5 e⁻ (per camera 4.8–8.4 e⁻) | 0.23 DN = 8.3 e⁻ (7.2–8.9 e⁻) | 0.80 DN = 8.2 e⁻ (8.1–8.4 e⁻) |
| electrons at the ceiling | 8 990 | 9 220 | 2 570 |
| whiteness (pixel-weighted) | 0.97–0.99 | 0.99–1.01 | 0.98–1.01 |
| σ / template σ, bins ≥ 10 DN | 1.71–1.94 (median 1.79) | 1.73–1.90 (median 1.79) | 3.31–3.58 (median 3.42) |
| laser frames: floor, share at it | 0 DN, 95.3 % | 0 DN, 95.4 % | (none) |
| laser frames: p99 | 5 DN | 4 DN | |

Pooled bins (σ, DN) against the template under the same estimator:

| level, DN | 3–4 | 9 | 22 | 31 | 44 | 63 | 74 | 88 | 105 | 125 | 148 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `rig6_coded` | 0.48 | 0.62 | 0.87 | 0.99 | 1.17 | 1.38 | 1.49 | 1.63 | 1.78 | 1.95 | 2.10 |
| `rig6_plain` | 0.49 | 0.61 | 0.87 | 0.99 | 1.16 | 1.36 | 1.49 | 1.64 | 1.79 | 1.88 | |
| `rig3_ringgrid` | | 1.20 | 1.67 | 1.90 | 2.18 | 2.58 | 2.79 | 3.05 | 3.27 | 3.50 | 3.91 |
| station template | 0.29 | 0.36 | 0.49 | 0.56 | 0.65 | 0.73 | 0.81 | 0.89 | 0.95 | 1.03 | 1.11 |

- **The two six-camera captures agree** to 1–3 % at every level, as they should: the same cameras
  and the same program seven minutes apart, two patterns.
- **The noise is white** (whiteness 0.97–1.01): no demosaicing, resampling or filtering in the
  cameras' output, so the operator reads it whole.
- **Temporal, not fixed-pattern** (an uncommitted cross-check, a scratch script, not the command):
  the two six-camera captures share their robot poses, so the background outside the display is
  the same scene twice. On pixels flat in both frames at the same level (10–30 DN), half the
  variance of their difference (where any fixed pattern cancels) is 0.49 / 0.76 / 1.02 DN² against
  the single-frame operator's 0.42 / 0.69 / 0.93: the noise is temporal; a fixed pattern, if any,
  is under about 0.07 DN² at these levels.
- **The camera's black is at code 0 and clipped**: 95 % of the laser frames' pixels read 0, and
  the target frames' lowest bins (2.5 DN, σ 0.45) leave no room for a pedestal. The read noise
  then depends on where black sits under 0: with black at −3 DN it would vanish. 0.2 DN is an
  upper value.
- **The three-camera rig clips at 252** (cam1 at 252–253), and 13–17 % of its target frames'
  pixels are saturated; its black level is not observable (no dark frames; the target frames'
  floor is 2–4 DN). Its read noise (0.8 DN) is fitted from bins down to 6 DN.
- **Laser frames** (six-camera): bins only from 1 to 7 DN, near the clipped black. σ 0.59 / 0.67 /
  0.80 / 0.89 DN at 3.4 / 4.4 / 5.4 / 6.7 DN (both captures alike), against the template's laser
  frame 0.39 / 0.40 / 0.45 / 0.50 (ratio 1.5–1.8, as the target frames'). The fitted slope
  (0.097–0.098 DN/e⁻) is 3.4× the target frames', where gain 4 says 4×; but the clipping mask keeps
  the pixels whose noise did not reach 0, which biases these bins low, and the intercept (0.02 DN²,
  under rounding's 1/12) shows it. Neither the laser frames' gain nor their read noise is resolved.

## Rendered frames (the station template)

Rendered station datasets read from the main checkout's git-ignored `local/` (Blender 5.2.2,
256 samples, `photometric_rig6.json` / `photometric_rig3.json`: the template above), not
re-rendered for this record, measured with `--black-level 2`:

| | σ at 30 / 80 / 150 DN | σ / template, median (range) | whiteness |
|---|---|---|---|
| `station_rig6_real_poses` (the real run's 20 poses, laser frames) | 0.47 / 0.90 / 1.28 | 1.03 (0.99–1.65) | 0.63–0.65 |
| `station_rig6_rep_p28` (15 representative poses) | 0.56 / 0.87 / 1.17 | 1.02 (0.98–1.27) | 0.77–0.80 |
| white cell `rig6_B90_cell` (30 views, 4096 samples) | 0.54 / 0.85 / 1.16 | 1.04 (0.99–1.05) | 0.63–0.77 |
| `station_rig3_real_poses` | (5 bins, 106–224 DN) | 1.58 (1.06–3.33) | 0.42–0.50 |

- The six-camera renders' single-pixel noise is the template's to a few per cent from 45 to
  150 DN; their brightest bins (180–200 DN) read 1.2–1.9× it, and the dark bins of the real-pose
  set (7–8 DN) 1.5–1.8×.
- Their whiteness (0.63–0.80) is well under the real frames' (0.97–1.01): part of their noise is
  correlated across pixels, and the operator reads that part low. The real frames have none. So
  the renders are quieter than reality pixel to pixel, and blotchier.
- The three-camera renders have too few flat areas (dense rings, a black background at exactly
  2 DN) for the estimator: 5 bins, whiteness 0.43. Not used.
- The rendered laser frames sit at the black level (2 DN, 20 % of the pixels) with a background to
  6 DN (p99); the real ones at 0 (95 %), p99 4–5 DN.

## Closure: the matched templates

The station's documents with K, read noise, black level and exposure replaced (exposure × the
ratio of the Ks, so the levels stay), measured by `--sensor` against the real frames:

| | template values | σ / model, bins ≥ 10 DN | σ / model, all bins |
|---|---|---|---|
| six-camera, `rig6_coded` | K 0.028 DN/e⁻, read 7.5 e⁻, black 0 DN, exposure ×0.277 | 0.98–1.04 (median 1.00) | 0.98–1.04 |
| six-camera, `rig6_plain` | the same | 0.98–1.03 (median 1.00) | 0.98–1.04 |
| three-camera | K 0.097 DN/e⁻, read 8.2 e⁻, black 2 DN, exposure ×0.080 | 0.98–1.03 (median 1.01) | 0.96–1.05 |

With the read noise at 3 e⁻ instead (one value for both frame kinds), the six-camera target frames
read 1.08–1.15× the model below 10 DN and 1.00–1.05 above; its laser frames then read 0.73–0.92×
the model (0.55–0.71× with 7.5 e⁻). The laser frames' noise lies between the template's laser
frame and the matched one at gain 4.

## Recommendation (applied in P29 step 1d, below)

| rig | `gain_dn_per_electron` (8 bits) | `read_noise_e` | `black_level_dn` | exposure | other |
|---|---|---|---|---|---|
| six-camera, target frames | 0.028 (from 0.00776) | 7.5 (from 3.1) | 0 (from 2), clipped | ×0.28 | |
| six-camera, laser frames | gain 4 relative kept: not resolved (above) | | 0 | ×0.28 | measure a laser frame with a pedestal, or a flat lit area, to settle it |
| three-camera | 0.097 | 8 | 2 (assumed) | ×0.08 | the readout clips at 252: the model has no ceiling below 2^bits − 1 |

The exposure factor keeps the rendered levels where they are; whether the template's photometry
(QE, transmission, f-number) or the real cameras' gain settings carry the factor is not something
noise can tell. A ceiling below the top code (the three-camera rig's 252) is not in etendue's
sensor model.

## Applied (P29 step 1d, 2026-12-19)

The owner applied the recommendation. The station's local photometric documents (both rigs, every
project that renders them) now hold the matched values, the six-camera laser frame keeping its
relative gain 4 with its exposure × 0.277 like the target frame's. `etendue station import`
writes them with `--sensor <rig>=<file>` (a rig's `bits`, `gain_dn_per_electron`,
`read_noise_e`, `black_level_dn`; the exposures scaled by the design's gain over the measured
one). The documents were edited in place, with the same arithmetic, rather than imported again,
because the station's design document has moved on since they were written.

`etendue real noise --sensor <the new document>` on the real frames, σ / model per bin:

| | target frames | model σ at 30 / 80 / 150 DN |
|---|---|---|
| six-camera, `rig6_coded` and `rig6_plain` | 0.94–1.10, mostly 0.98–1.04 | 0.98 / 1.54 / 2.08 DN |
| three-camera | 0.96–1.05 | 1.85 / 2.88 / 3.88 DN |

The six-camera laser frames read 0.53–0.71× the model, as above: not resolved.

## What this does not measure

- Noise correlated across pixels in the renders: the whiteness flags it, but the command measures
  noise at the scale of one pixel; a multi-scale measure would size it.
- PRNU and DSNU separately from temporal noise (single frames; the pair cross-check above is the
  only split, at 10–30 DN).
- The laser frames' gain and read noise (clipped black, no flat lit area).
- The three-camera rig's black level.

## Reproduce

```bash
cargo build --release -p etendue-cli
etendue real noise rig6_coded -o rig6_coded.json --sensor <calibration_lab>/photometric_rig6.json
etendue real noise rig6_plain -o rig6_plain.json --sensor <calibration_lab>/photometric_rig6.json
etendue real noise rig3_ringgrid -o rig3.json --sensor <calibration_lab>/photometric_rig3.json
etendue real noise <calibration_lab>/datasets/station_rig6_real_poses -o render.json \
    --sensor <calibration_lab>/photometric_rig6.json --black-level 2
cargo test -p etendue-cli --lib real::noise -- --nocapture    # the validation tables
```

The dataset ids resolve through the git-ignored `local/datasets.toml`; `<calibration_lab>` is the
private station project under `local/projects/`.

## When and where

- Measured 2026-12-19, Apple M4 Pro, rustc 1.95.0, release build.
- etendue commit `617d7ea`, branch `p29/real-noise` (from `e39d9b2`).
