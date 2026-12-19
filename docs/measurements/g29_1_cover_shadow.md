# G29.1 — light through the cover by next-event estimation (P29 step 1a)

- **Gate** (set by the architect, as stated): on G24.3's set-up, against the converged caustic
  render, (a) the white and black levels under the clear cover within **1 %**, under the light
  table and under ambient light only, the target level (0°) and tilted 24°; the anti-glare cover
  reported; (b) the render's noise at 256 samples per pixel at most **1/3 of the sensor's**
  (station IMX287 template: 6.9 µm, full well 33 000 e⁻, read noise 3.1 e⁻, QE 0.52 at 405 nm,
  0.124 DN/e⁻ at 12 bits) at white and black, from two seeds of a noise-free 16-bit render, as
  [g28_white_cell.md](g28_white_cell.md) measured it.
- **Result: FAIL as set, on both parts.**
  - (a) **Levels: FAIL.** Black under the table at 24° is **+1.02 %** against the 1 % limit. Every
    other clear row is within 0.83 %.
  - (b) **Noise: FAIL.** On the station's frames the render's noise at 256 samples is **0.19 to
    1.0×** the sensor's, against the 0.33× limit. Meeting it would take about **2 300 samples per
    pixel**: 9× the samples for the worst frame (1.0×), at 1/√spp. The same frame then takes
    about 9× the time.
  - For reference only, not as a pass: the noise was 1 to 5× the sensor's under the table before
    this change, and on G24.3's covered paper it falls from 15–34 % to 2.2–4.2 % per pixel.
  - The laser frame is measured in (c). Its stripe and depth views match the caustic render's
    within the render's own two-seed noise.
- **(b) restated by the owner (2026-12-19, P29 step 1d):** the image's total noise may exceed the
  real camera's by at most 10 %, that is the render's σ at most **0.46 × the real camera's σ** at
  the same level, at 256 samples, white and black, judged against the real six-camera law
  ([p29_real_noise.md](p29_real_noise.md)), the three-camera law reported. The criterion as first
  set (1/3 of the template's) and its FAIL stay above.
- **Result as restated: (b) PASS** with step 1d's defaults (supersampling 2, the cover's camera
  rays split, the measured sensor, blur with a derived margin): **0.04–0.23×** the six-camera
  cameras' σ (0.02–0.12× the three-camera's), against 0.46×. Against the template it is
  0.07–0.45×: still FAIL as first set (frame 1's white 0.45, frame 3's black 0.42). (a) re-run
  with the split: worst clear row +1.04 %, FAIL as before (the same row; 0.02 % is the test's own
  noise). Section [(b) re-judged](#b-re-judged-p29-step-1d).
- **Measured:** 2026-12-19 on commit `98b3a6f` (branch `p29/cover-shadow`; the work tree
  before it was committed, the same code). Blender 5.2.2 LTS (pinned series 5.2), GPU (Metal, M4
  Pro), adaptive sampling off. Step 1d's re-judgement and re-run on branch `p29/real-sensor` at
  `9d943e6`.
- **Command:** `cargo test --release -p etendue-cli --test g29_1_cover_shadow -- --ignored --nocapture`
  (`crates/etendue-cli/tests/g29_1_cover_shadow.rs`; the set-up is `tests/g24/ring_cell.rs`,
  shared with G24.3's convergence study). `ETENDUE_G24_REUSE=1` measures an earlier run's EXRs.

## What changed

The job's `render.cover_light` (`RenderSettings::cover_light`, `CoverLight`) picks how light
reaches a pattern under a cover. `next_event` is the default; `caustic`, the old behaviour, is
the reference. In `materials.cover_light_nodes`:

1. **Camera rays** refract into the cover and see its mirror image exactly as before (Glass
   BSDF). G24.3's geometry is unchanged (G24.3 (i) re-run). The passes the laser compositor
   reads, and the laser's depth view, are bit-identical across modes, measured in (c).
2. **Shadow rays** (next-event estimation from the pattern) cross the top face in a straight
   line, a Transparent BSDF of `T(θ)/n²`. `T = 1 − F(θ, n)` is Fresnel's transmittance at the
   ray's angle to the cover's normal, taken as the outside angle.
3. **Rays leaving the pattern** (diffuse or glossy depth at least 1, not singular, inside) meet
   the top face as a mirror of Fresnel's internal reflectance (total internal reflection
   included) plus the same straight pass of `T(θ)/n²`. The mirror keeps the light the face
   returns onto the pattern and its halo by the ink. The straight pass makes a ray that reaches
   a light this way carry next-event estimation's own weight, so multiple importance sampling
   stays consistent. Refraction through the top is never sampled from there.
4. **The sides** refract (Glass BSDF) for rays leaving the pattern: the light that comes in
   through a side, which an unbounded slab does not have. Their straight pass uses the top
   face's angle, the one an unbounded slab would have.
5. **After a mirror reflection in the glass** (a singular ray), a ray meets the Glass BSDF.
6. **The pattern's specular layer**, under a cover lit this way, is the one straight light must
   meet (`materials.straight_specular`): GGX α × n, Fresnel's F₀ × n².

And, for all photometric renders: Russian roulette spares the first four bounces
(`min_light_bounces = 4`). The light table is cut into 16 concentric bands; a tapered table
gets one material per band (`shapes.band_means`).

### Why `T(θ)/n²` is exact for a Lambertian pattern

Cycles carries radiance across a refraction unscaled, so inside the glass it renders the basic
radiance `L/n²`. With the refracted light (the caustic render), the irradiance under the top face is

  `E = ∫ T L(ω_o) cos θ_i dω_i = (1/n²) ∫ T(θ_o) L(ω_o) cos θ_o dω_o`,

since `cos θ_i dω_i = cos θ_o dω_o / n²` (Snell, `sin θ_o = n sin θ_i`). A straight shadow ray in
the direction `ω` with the weight `T(θ)/n²` integrates the same expression in `ω = ω_o`. The point
where the straight ray leaves the glass is off the refracted one by at most `t·tan θ`, which is
nothing at 175 mm. A Lambertian pattern takes only `E`, so its level is exact. The internal
reflection over the hemisphere, `∫(F_int + T/n²) cos θ dω = π`, neither gains nor loses light.

### What the prototypes showed (a checker target, 720 × 540, 256 samples)

| Variant | Effect |
|---|---|
| Straight shadow rays without `1/n²` | +102 % (G24.5's direct prototype) |
| Shadow rays straight, no internal mirror | −8 to −10 % on paper: the halo is pattern-dependent and must be traced |
| Russian roulette from bounce 0 (Cycles' default) | 4× the noise on black: the ink's path was cut at the cover 84 % of the time |
| One band for the table, against 16 | bare noise 1.7 % against 0.5 % per pixel: Cycles' light tree picks long slivers badly |
| A tapered table in one material, against one per band | station frames, bare: 1.7 % against 1.0 %, the same level: the light tree takes a linked strength as 1 |
| Side faces as the top (mirror, straight pass at the side's own angle) | 24°: −7 % (black) to −12 % (white) over the last 7 mm at the right edge |
| Sides refracting, the straight pass after any mirror too | 24°: +5 % at the left edge: straight light at the outside angle, after a side's total reflection, reaches 9 mm in where real light reaches 0.7 mm |
| The pattern's specular layer as it is | black −1.0 % (0°) and −0.6 % (24°): the lobe is met at the outside angle |

Cycles' caustic switches stay on. Reflective caustics carry the internal reflection (8 % of the
paper's level under the table); refractive caustics carry the light through the sides. With
next-event estimation nothing is counted twice.

## (a) Levels

G24.3's set-up: the coded ring grid (pitch 8 mm, white 0.20, black 0.025, a specular front of
relative index 1.047 with a 15° lobe) at h = 175 mm, level and tilted 24°, 720 × 540 at 610 px
across the board. Two covers, 1.6 mm, n = 1.5, clear and with the 15° anti-glare finish. The
light is the 125–350 mm table at radiance 1 (no ambient) or a uniform world of radiance 1 (no
light). Reference: `CoverLight::Caustic` at 4096 samples per pixel, seeds 0 and 1. Test:
next-event estimation at 256 samples, seeds 0 and 1. The patches are G24.3's: white paper more
than 1 mm from ink, the markers' ink rings 0.25 mm inside their edges, without pixels whose
mirror ray reaches the table (widened by 15°). Each level is the mean of both seeds; the
reference's standard error is half their difference.

```text
G29.1: next-event estimation at 256 samples/px against the caustic render at 4096
  light   cover     pose      W caustic  W next-ev     diff   ref SE   B caustic  B next-ev     diff   ref SE  noise W noise B s/frame   ref s
  table   bare      h175                  0.093878                                 0.016130                      0.62%   1.11%    3.07
  table   bare      h175t24               0.086527                                 0.015970                      1.22%   1.76%    2.76
  table   clear     h175       0.040635   0.040727   +0.23%   0.013%    0.005192   0.005205   +0.26%   0.002%    2.23%   2.26%    6.06    94.4
  table   clear     h175t24    0.038190   0.038507   +0.83%   0.012%    0.004625   0.004672   +1.02%   0.002%    4.23%   4.10%    5.51    70.1
  table   antiglare h175       0.045509   0.044751   -1.66%   0.007%    0.009551   0.009439   -1.17%   0.009%    2.07%   2.41%    6.97   162.8
  table   antiglare h175t24    0.043955   0.043284   -1.53%   0.003%    0.009766   0.009665   -1.04%   0.003%    3.86%   3.97%    6.57   153.8
  ambient bare      h175                  0.239020                                 0.072609                      0.25%   0.35%    2.85
  ambient bare      h175t24               0.240483                                 0.073430                      0.26%   0.33%    3.20
  ambient clear     h175       0.125090   0.125572   +0.39%   0.002%    0.051121   0.051221   +0.19%   0.001%    3.39%   3.42%    4.94    39.9
  ambient clear     h175t24    0.133679   0.134323   +0.48%   0.000%    0.052128   0.052231   +0.20%   0.000%    3.22%   3.26%    3.71    30.8
  ambient antiglare h175       0.126462   0.125159   -1.03%   0.001%    0.051405   0.051252   -0.30%   0.000%    3.56%   4.46%    3.80    49.0
  ambient antiglare h175t24    0.135482   0.137044   +1.15%   0.003%    0.052571   0.052540   -0.06%   0.004%    3.64%   4.51%    3.61    52.0
  worst level difference, clear cover: 1.02% (gate 1%): FAIL
```

- **The failing row** is black under the table at 24°, +1.02 %. The pattern's specular layer is
  2.9 % of the black level there (the caustic render with and without it), and next-event
  estimation meets it through the remapped lobe (item 6). Without the remap black read −1.0 % at
  0° and −0.6 % at 24° (1024 samples, one seed); with it +0.26 % and +1.02 %. The remap is exact
  for a view along the normal. At 24° the camera's refracted ray is at 16°, and the lobe stays
  centred on its mirror direction, where the outside light comes from 24°.
- **The anti-glare cover** reads 1.0–1.7 % low under the table. Its rough top face spreads the
  light it transmits, which a straight pass through the face's mean normal does not do, and its
  internal reflection is not singular, so item 5 does not apply to it.
- **Noise** per pixel on G24.3's covered paper at 256 samples: 2.2 % (0°) and 4.2 % (24°),
  against 14.9 % and 15.8 % for the caustic render at 256 samples
  ([g24_3_cover.md](g24_3_cover.md)). On black: 2.3 % and 4.1 %, against 31 % and 34 %. That is
  the noise of the caustic render at 14 to 190 times the samples. What is left is mostly
  Cycles' draw between the internal mirror and the straight pass (about half: 2.6 % → 1.2 % at
  0° without the mirror, which a render cannot drop), and the light table's own sampling (bare
  0.6–1.8 %).
- **Time** per 720 × 540 frame at 256 samples: 5.5–7.0 s covered, 2.8–3.2 s bare, from the
  interval between frames in one Blender run, the run alone on the GPU. The caustic render
  took 2.7 s covered and 2.3 s bare at 256 samples (G24.3). Next-event estimation costs about
  twice the time per sample, for the noise of 14 to 190 times the samples.

## (b) Noise against the sensor's, on the station's frames

The station's six-camera rig (camera 0, 916 × 684 at 6.9 µm) on the soft-edged table, three
level views of the covered display (1.55 mm, n = 1.52), the white-cell study's arm A frames at
256 samples. Two seeds of a noise-free 16-bit render (`photometric.noiseless`) give the render's
own noise at the 8-bit frame's scale; the sensor's is its shot and read noise at the same level.
The method and the quartile levels are g28_white_cell.md's.

| Frame | bright level | render σ | sensor σ | ratio | dark level | render σ | sensor σ | ratio |
|---|---|---|---|---|---|---|---|---|
| 1 | 76.5 DN | 0.60 | 0.76 | 0.79 | 15.7 DN | 0.19 | 0.33 | 0.57 |
| 2 | 168.7 DN | 1.13 | 1.14 | 1.00 | 18.5 DN | 0.22 | 0.36 | 0.60 |
| 3 | 152.2 DN | 0.20 | 1.08 | 0.19 | 30.5 DN | 0.43 | 0.47 | 0.90 |

Before this change (g28_white_cell.md, arm A): render σ 0.9–3.7 DN bright and 1.4–2.4 DN dark,
1 to 5 times the sensor's. Now 0.19 to 1.0 times. The gate asks for 0.33 times, so about 9 times
the samples (about 2 300) for the worst frame, at 1/√spp. The three frames took 34–38 s in all, Blender's
start included.

## (b) re-judged (P29 step 1d)

The same frames, with P29 step 1d's defaults: supersampling 2, a camera ray at the clear cover
split into its mirror (a second view layer) and its refraction (both measured in
g29_2_final_gather.md's section on step 1d), blur as the frames' documents state it with a
derived margin, and the six-camera rig's measured readout (K 0.028 DN/e⁻ at 8 bits, read noise
7.5 e⁻, black 0; the exposure × 0.277, so the levels are unchanged; ×64 for the noise-free 16-bit
variant). Two seeds at 256 samples; the method as above. Real σ: the six-camera law
`sqrt(0.128 + 0.0284·level)` and the three-camera law `sqrt(0.727 + 0.0974·(level − 2))`, DN.

| frame | white: level, render σ | / real six | / real three | / template | black: level, render σ | / real six | / real three | / template |
|---|---|---|---|---|---|---|---|---|
| 1 | 74.6 DN, 0.34 | 0.23 | 0.12 | 0.45 | 13.0 DN, 0.084 | 0.12 | 0.06 | 0.27 |
| 2 | 166.8 DN, 0.31 | 0.14 | 0.08 | 0.27 | 16.4 DN, 0.10 | 0.13 | 0.07 | 0.29 |
| 3 | 150.3 DN, 0.080 | 0.04 | 0.02 | 0.07 | 27.7 DN, 0.20 | 0.20 | 0.11 | 0.42 |

- **PASS as restated:** 0.04–0.23× the six-camera cameras' σ, against 0.46×.
- **FAIL as first set:** 0.07–0.45× the template's σ, against 0.33×, on two of six levels.
- Render σ before: 0.60 / 1.13 / 0.20 DN (white), 0.19 / 0.22 / 0.43 DN (black). The levels
  moved by up to −2.8 DN (black of frame 3): the supersampling and the blur change the
  quartile's edge pixels, not the light.
- Time: 42 s a frame in Blender (canonical 1832 × 1368 at 256 samples), against 34–38 s for the
  three frames before, Blender's start included.

**(a) re-run with the split.** The clear rows' levels and noise, the rest bit-identical:

| row | W diff | B diff | noise W | noise B | s/frame |
|---|---|---|---|---|---|
| table clear h175 | +0.23 % | +0.25 % (was +0.26) | 2.13 % (2.23) | 2.17 % (2.26) | 5.9 |
| table clear h175t24 | +0.83 % | **+1.04 %** (was +1.02) | 4.06 % (4.23) | 3.97 % (4.10) | 5.6 |
| ambient clear h175 | +0.39 % | +0.18 % (+0.19) | 3.04 % (3.39) | 1.01 % (3.42) | 3.6 |
| ambient clear h175t24 | +0.48 % | +0.20 % (+0.20) | 2.91 % (3.22) | 1.02 % (3.26) | 3.3 |

Still **FAIL** on the same row. Under ambient light, where the veil is most of the black's level,
the black's noise falls 3.4×; under the table, where the veil holds little light, by 4 %. The
first run of this re-run rendered nothing split: the job holds a clear and an anti-glare cover,
and the split was then refused whenever a cover was rough. The anti-glare cover now takes part
(sampled whole in the scene's layer, held out of the veil's).

## (c) The laser frame

This section measures the laser path; it is not inferred from the design. The station's
six-camera rig, laser 0, its laser frame on the display under its clear cover (1.55 mm, n 1.52), in one level view (the white-cell
study's arm A, capture 2: the 90 µs laser exposure at gain 4, the table on). It is rendered by
`etendue render` with `cover_light` caustic and next_event, seeds 0 and 1 each, 256 samples. It
is noise-free at 16 bits (gain 64× the 8-bit one), with no blur. For the caustic runs the job was
switched by a local, uncommitted change to the CLI, since the CLI has no flag for it.

Per stripe column (720 of 720 columns, in all four renders), the measures are:
- the centroid of the pixels above half the peak within ±8 rows;
- their RMS width;
- the peak above the column's median;
- that median.

Each mode's value is the mean of its two seeds. Its standard error is half the seeds' difference.

| Per column | next_event | caustic | difference: mean, RMS, max | SE per column: next_event, caustic |
|---|---|---|---|---|
| centre | 277.4222 px | 277.4222 px | −0.00001, 0.0004, 0.005 px | 0.00014, 0.00036 px |
| peak | 7027.1 DN | 7027.2 DN | −0.10 DN (−0.001 %), 1.8 DN, 8.3 DN | 0.75, 1.5 DN |
| RMS width | 0.4112 px | 0.4112 px | −0.00004, 0.0009, 0.016 px | 0.00015, 0.00095 px |
| background (median) | 64.51 DN | 64.12 DN | **+0.39 DN (+0.61 %)**, 0.62 DN, 2 DN | 0.22, 0.31 DN |

- **Centre, peak and width:** the differences are the renders' own noise. Their RMS (0.0004 px,
  1.8 DN, 0.0009 px) equals the combined standard error of the two means (0.0004 px, 1.7 DN,
  0.0010 px).
- **Background:** next_event reads 0.6 % higher, against a combined SE of 0.38 DN per column.
  This is the pattern under the table seen at the laser frame's exposure. It is the level
  difference of (a), not the laser's.
- **Passes and depth view:** the camera's Depth, Normal and Diffuse Color passes, which the
  compositor builds the stripe from, are bit-identical across modes and seeds. So are the
  laser's depth view (its shadows) and that view's Normal and Diffuse Color passes. Only
  Combined differs, by the render's noise (camera: largest difference 0.091 across modes,
  against 0.072 between seeds).

## Re-run gates

| Gate | Before | Now |
|---|---|---|
| G24.1 (table irradiance, 2 %) | pass | pass, worst 0.055 % (SE 0.038 %) |
| G24.3 (i) feature shift (0.05 px) | pass | pass, worst 0.0266 px |
| G24.3 (ii) one air–glass interface (10 %) | pass | pass, 0.04000 against F₀ = 0.04000 |
| G27.2 (tapered table, 2 %) | pass, worst 0.047 % | pass, worst 0.086 % (SE 0.057 %) |
| G28.1 (ambient: Lambertian and the veil, 2 %) | pass, worst 0.023 % | pass, worst 0.023 %; the covered patch (reported) +0.166 % against Saunderson's +0.175 % before, at half the standard error |

G24.3's convergence study renders with `CoverLight::Caustic`, so its record keeps its meaning.

After step 1d (the split, `9d943e6` and later), re-run 2026-12-19: G24.1 PASS, worst 0.055 %;
G24.3 (i) PASS, worst 0.0264 px; G24.3 (ii) PASS, 0.04000 ± 0.00000 against F₀ = 0.04000 (the
mirror is now weighted by `F`, not drawn, so it has no noise); G27.2 PASS, worst 0.086 %; G28.1
PASS, worst 0.020 % (the veil patch, which is all mirror branch: +0.020 %), the covered patch
+0.164 % (reported). G24.1 and G27.2 have no cover, so the split does not apply to them.

## Notes

1. **Why a 4096-sample reference with two seeds.** The caustic render is unbiased; its noise
   at 4096 samples is about 3.7 % per pixel on white and 7.7 % on black (G24.3's 1024-sample
   figures halved). Over the patches'
   9 000 to 22 000 pixels and two seeds, the standard error of the mean is 0.01 % or less,
   which the table states.
2. **Not done:** the render's own noise beside the sensor's in `etendue render`'s summary. It
   needs a second seed, or a variance pass that Cycles does not write, so it is not cheap.
3. **What this does not show:** that the remapped specular layer is right for other lobes or
   larger tilts (it is exact along the normal only), or a cell's light after many bounces
   (step 1b).
