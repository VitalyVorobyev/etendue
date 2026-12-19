# G29.2 — an enclosure rendered by final gather (P29 step 1b)

- **Gate** (PLAN.md, as set by the architect):
  - (a) a rendered enclosure by final gather within **3 %** of the radiosity solve on G28.2's
    cases: the empty closed 1 m cell, four cove strips, ρ 0.56 / 0.90 / 0.95; the walls'
    radiance and the cards' irradiance;
  - (b) on the furnished cell (the white-cell study's B90 arm: robot, housing, pedestal and cove
    fixtures inside), the frame's levels within **3 %** of a converged brute-force render. The
    levels are the white and black of the covered target, a wall and the ceiling seen directly,
    and the veil in the cover;
  - (c) the frame's render noise at 256 samples per pixel at most **1/3 of the sensor's**
    (station IMX287 template), at white and black, from two seeds of a noise-free 16-bit render;
  - (d) reported: the time per frame with the gather, and the gather alone.
- **Result: (a) PASS, (b) PASS, (c) FAIL as set.**
  - (a) Worst gated error **1.54 %**: the ceiling at ρ = 0.56, where G28.2's own brute-force
    render reads −1.70 %, because the reference's 16³ patches are coarse there. Final gather
    agrees with G28.2's brute-force render within that render's standard error on every row.
  - (b) Worst **−0.81 %** (the ceiling seen directly); the target within −0.51 to +0.34 %; the
    veil within +0.12 %. The reference is 16 384 samples per pixel (8 192 × 2 seeds), with a
    standard error of 0.003–0.11 %.
  - (c) **0.91 to 1.64×** the template sensor's σ at 256 samples, against the 0.33× limit.
    Meeting it would take about **6 300 samples per pixel**. Against the real six-camera
    cameras' measured σ (p29_real_noise.md's law), the ratio is 0.47–0.82×.
  - (d) Gather **10–17 s** a pose (median 11). One 720 × 540 frame takes **9–15 s** after it, so
    **20–28 s** a pose for one camera. Brute force took 4.3 s an image at 256 samples, with 20×
    the noise.
- **(c) restated by the owner (2026-12-19, P29 step 1d):** the image's total noise may exceed the
  real camera's by at most 10 %, that is the render's σ at most **0.46 × the real camera's σ** at
  the same level (√(1 + 0.46²) = 1.10), at 256 samples, white and black, judged against the real
  six-camera law (p29_real_noise.md), the three-camera law reported. The criterion as first set
  (1/3 of the template's) and its FAIL stay above.
- **Result as restated: (c) PASS** with step 1d's defaults (supersampling 2, the cover's camera
  rays split, the measured sensor, blur with a derived margin): **0.25–0.39×** the six-camera
  cameras' σ (0.13–0.21× the three-camera's), against 0.46×. Against the template it is still
  0.53–0.77×: FAIL as first set. (b) re-run with the split: PASS, worst −0.82 %. Section
  [(c) re-judged](#c-re-judged-p29-step-1d).
- **Measured:** 2026-12-19 on branch `p29/final-gather` (base `e994c22`; the work tree this
  record is committed with). Step 1d's re-judgement on branch `p29/real-sensor` at `9d943e6`
  (the derived margin limited to the captures in the same change: the margin does not change
  these frames, see below). Blender 5.2.2 LTS (pinned series 5.2), GPU (Metal, M4 Pro),
  adaptive sampling off.
- **Commands:**
  - (a): `cargo test --release -p etendue-cli --test g29_2_final_gather -- --ignored --nocapture`
    (`crates/etendue-cli/tests/g29_2_final_gather.rs`; G28.2's set-up is shared through
    `tests/g28/mod.rs`). `ETENDUE_G24_REUSE=1` measures an earlier run's EXRs.
  - (b), (c): `etendue render --photometric … --samples 256 --seed 0|1` and
    `--enclosure-light path-traced --samples 8192`, on the white-cell study's private documents
    (local harness; aggregates only here).

## What changed

The job's `render.enclosure_light` (`RenderSettings::enclosure_light`, `EnclosureLight`;
`etendue render --enclosure-light`) picks how an enclosure is lit. `final_gather` is the
default, and so is what the studio renders. `path_traced`, the old behaviour, is the
reference. `gather.py` and `wallmap.py` do the work. For every pose with an image output,
before its images:

1. **Coarse map** (stage `path`): the walls are Lambertian, as in a brute-force render. Cycles
   bakes the Diffuse pass (direct, indirect, colour) of each inner wall face into an image of
   15.6 mm texels, at 4 × the frame's samples per texel. Every bounce is traced, with everything
   standing in the cell present.
2. **Fine map** (stage `gather`): the walls emit the coarse map and reflect nothing; the same
   texels are baked again at 4 × the frame's samples. That is one more bounce, with the coarse
   map's noise averaged over everything each texel sees.
3. **Frame** (stage `frame`): the walls' inner faces emit the fine map and reflect nothing.
   Everything else keeps its material, and the frame is path traced as before.

If the walls' radiance is exact, walls that emit it give every other point its exact light: the
method is unbiased up to the map's resolution and noise. Further details:

- The outer faces of the walls stay Lambertian in every stage.
- Each face is cut into tiles of 125 mm, each with its own material. Its emission strength is the
  tile's mean of the map and its colour the map over that mean: Cycles' light tree weighs an
  emitter by its material's strength and takes a strength read from an image as 1 (as G29.1
  found for the light table). The tiles' inner side is sampled by next-event estimation.
- A laser frame reads the walls' albedo from an AOV (`EtendueAlbedo`, added to the Diffuse
  Color pass by etendue-synth's `read_exr_passes`), since the walls have no diffuse closure in
  the frame.

Where each path is carried:

| path | carried by |
|---|---|
| strip → target, direct | the frame (the strips stay lights; through the cover by G29.1's next-event estimation) |
| strip → wall(s) → target | the map (the strip's direct light on a wall and all wall-to-wall bounces), then the frame: the target's next-event estimation and BSDF rays reach the emitting wall |
| wall → object → target (robot, housing, fixtures) | the frame: the object keeps its material and is lit by the emitting walls |
| object → wall → target | the map: the bakes see every object as posed, so a wall's radiance includes what the robot and fixtures send onto it |
| the camera seeing a wall directly | the fine map, read bilinearly by the camera ray |
| the cover's mirror image of a wall | the frame: a camera ray mirrored by the glass reaches the emitting wall |
| the laser frame | the frame, as in any laser render: the stripe is composited on the Diffuse Color pass, and the walls' albedo comes from the AOV. The scene's light left on (`--laser-ambient`, a `laser_frame`) is the walls' map, as in the target frame |

**Reuse across cameras and poses.** A pose's gather serves every camera of that pose; it is
redone for every pose, because the robot moves and changes the walls' light. The error of
reusing one pose's gather for the next ones was measured (below) and is not used.

### The bake surface

Cycles bakes a texel from samples spread over it, but keeps them on the triangle that holds the
texel's centre. A texel crossed by a triangle's edge is therefore the mean of the part on one
side only, off its centre by up to a sixth of a texel. This was measured: an emission-only bake
of a linear ramp was off by ±0.02 on texels cut by a diagonal at 8 texels a side. On the tiles'
diagonals it biased G28.2's walls against each other by −0.67 / +0.91 % at ρ = 0.56 and
−0.25 / +0.14 % at 0.9, by orientation. A Box pixel filter did not change it. The maps are
therefore baked on a separate surface:

- one triangle per face, twice the face's size, 10 µm inside the wall, with UVs (0,0), (1,0),
  (0,1);
- so the face is the first quadrant of a 2n × 2n bake image, one triangle holds every texel,
  and the quadrant is copied into the n × n emitter image;
- the surface is visible to camera rays only, which is what the bake needs (a surface invisible
  to every ray bakes zeros), and hidden in the frame.

After this change the walls agree to within their noise (rows below).

### The coarse map's texels: the cove fixtures

The first version baked the coarse map on 62.5 mm texels at 16 × the frame's samples. That
version gave G28.2's empty cell within 0.35 % of the radiosity, but missed on the furnished cell
by up to −4.6 %:

| furnished cell, first version (62.5 mm coarse texels) | error against 16 384 samples |
|---|---|
| target white / black | +2.23 to +2.81 % / +2.40 to +2.86 % |
| wall / ceiling seen directly | +2.88 to +2.95 % / −4.53 to −4.56 % |
| veil | +1.81 to +3.23 % |

The cause was found by rendering the empty cell with only the cove fixtures in it. Wall and
ceiling probes at 256 samples were compared with brute force at 2 048 samples, one seed each:

| coarse texels, fine texels | coarse samples per frame sample | ceiling | wall |
|---|---|---|---|
| 62.5 mm, 15.6 mm (first version) | 16 | −3.35 % | +1.78 % |
| 62.5 mm, 7.8 mm | 16 | −3.46 % | +1.72 % |
| 62.5 mm, 15.6 mm, the fine gather iterated twice / three times | 16 | −1.29 / −1.56 % | +0.82 / +0.32 % |
| 31.3 mm, 15.6 mm | 16 / 4 | −1.37 / −1.32 % | +0.53 / +0.38 % |
| 15.6 mm, 15.6 mm (**adopted**) | 16 / 4 | −0.70 / −0.64 % | +0.17 / +0.46 % |
| 15.6 mm, 7.8 mm | 16 | −0.83 % | −0.07 % |

The fine texels do not matter; the coarse ones do, and the error is roughly proportional to
their size. A coarse texel that straddles a fixture's lip spreads the strip's light, which should
stay behind the fixture, over the open wall. The fine gather then passes that error on, one
bounce removed. Both maps now have 15.6 mm texels at 4 × the frame's samples (1 024 each at 256),
which costs about 1.9× the first version's gather. G28.2's empty cell moves *away* from its
radiosity on the ceiling at ρ = 0.56 (−0.35 → −1.54 %) and *towards* G28.2's brute-force render
there (−1.70 %): the first version's coarse texels matched the reference's 16³ patches, and the
two shared the same discretisation error.

## (a) G28.2's cases

256 samples, seeds 0 and 1, 160 × 160 px per probe camera. Error against the 16³-patch radiosity
(gated: walls, floor, ceiling, level and upright cards). G28.2's brute-force render at 1 024
samples is given for comparison (its record, SE 0.06–0.13 %).

| ρ | walls | floor | ceiling | level / upright card | over strip (reported) | worst | brute force (G28.2), walls / ceiling / cards |
|---|---|---|---|---|---|---|---|
| 0.56 | −0.40 to −0.46 % | −0.12 % | **−1.54 %** | −0.24 / −0.47 % | +26.1 % (point gather −1.26 %) | 1.54 % | −0.30 to −0.67 / −1.70 / −0.35, −0.49 % |
| 0.90 | −0.11 to −0.13 % | −0.05 % | −0.37 % | −0.11 / −0.18 % | +12.4 % (−0.46 %) | 0.37 % | −0.11 / −0.34 / −0.17, −0.12 % |
| 0.95 | −0.03 to −0.06 % | −0.01 % | −0.16 % | −0.13 / −0.16 % | +7.8 % (−0.22 %) | 0.16 % | −0.04 to +0.04 / −0.07 / reported |

- **PASS**: worst 1.54 % against 3 %. "Over strip" is the patches' step at a strip, not a gated
  row: against the point gather of the solve (`gathered_radiance`) it is within 1.3 %.
- Noise per pixel of the probes at 256 samples: walls 0.53–0.60 % (ρ 0.56), 0.24–0.26 % (0.9),
  0.20–0.21 % (0.95); cards 0.84–2.2 %. Seed-to-seed SE of the probe means 0.000–0.075 %.
- Gather 5.6 / 10.2 / 17.7 s (ρ 0.56 / 0.9 / 0.95: the coarse bake follows more bounces); the
  160 px frame 0.4–0.5 s after it.

## (b) The furnished cell: levels

The white-cell study's B90 arm: rig6 camera 0 at three poses of the representative set, the
covered target (the ring-grid print). Two probe cameras look at a wall and at the ceiling from the
cell's interior, read from the EXRs (their 16-bit PNGs saturate). A veil scene keeps the cover
and removes the print's light, so the frame holds only the cover's mirror image. Final gather at
256 samples (seeds 0 and 1, averaged) is compared with brute force at 8 192 samples × 2 seeds.

- White and black are the top and bottom quartiles of the reference frame (DN at the frame's
  8-bit scale).
- The probes and the veil use the image's central half.
- The reference's standard error comes from 16-px blocks of its seed difference.

| level | reference | error, final gather | reference SE |
|---|---|---|---|
| target white, poses 1/2/3 | 89.4 / 124.0 / 116.8 DN | −0.51 / −0.06 / +0.00 % | 0.02 % |
| target black | 18.2 / 28.6 / 40.8 DN | +0.13 / +0.34 / +0.29 % | 0.03–0.05 % |
| wall seen directly | 5.27 / 5.31 / 5.24 (linear) | +0.41 / +0.22 / +0.38 % | 0.006 % |
| ceiling seen directly | 12.59 / 12.62 / 12.54 (linear) | **−0.81** / −0.76 / −0.81 % | 0.003 % |
| veil | 4.3 / 44.2 / 24.8 DN | +0.00 / +0.08 / +0.12 % | 0.04–0.11 % |

**PASS**: worst −0.81 % against 3 %. The ceiling's −0.8 % matches the cove-fixture study's
remainder at 15.6 mm (−0.64 to −0.70 %): the texel effect at its adopted size. The reference
took 2 595–2 929 s per seed for 3 poses × 3 cameras, and 591–621 s for the veil scene.

## (c) The furnished cell: noise

Two seeds of the noise-free 16-bit frame (gain ×64; DN = PNG/64). Render σ = std((a − b)/√2) on
the top and bottom quartiles of the frame. Two sensor references at the same level:

- the **template**, `sqrt(level/K + 3.1²)·K` with K = 0.00776 DN/e⁻ (the gate's reference);
- the **real** six-camera cameras, `sqrt(0.128 + 0.0284·level)` DN, the pooled law of
  `rig6_coded` in [p29_real_noise.md](p29_real_noise.md) (black 0). This is reported only.

| pose | white: level, render σ | / template | / real | black: level, render σ | / template | / real |
|---|---|---|---|---|---|---|
| 1 | 89.2 DN, 0.99 | 1.19 | 0.61 | 18.2 DN, 0.55 | **1.47** | 0.69 |
| 2 | 124.1 DN, 1.32 | 1.34 | 0.69 | 28.7 DN, 0.74 | **1.57** | 0.77 |
| 3 | 116.8 DN, 0.87 | 0.91 | 0.47 | 40.8 DN, 0.93 | **1.64** | 0.82 |

- **FAIL**: 0.91–1.64× the template's σ, against 0.33×. At 1/√spp, 1.64× reaches 0.33× at about
  **6 300 samples per pixel**: (1.64/0.333)² × 256. The noise was the same with the first
  version's maps (0.93–1.65×); this change cut the bias, not the noise.
- **Against brute force at the same samples:** g28_white_cell.md measured 20–25 DN (bright) and
  8–15 DN (dark) on these frames at 256 samples, 20× the sensor. Final gather is 15–25× quieter
  at the same samples.

**What is left of the noise (measured).** Unblurred EXR, camera 0, three poses:

- The noise per canonical pixel is 2.0–3.7 % (white) and 4.8–10.6 % (black).
- About 90 % of the black's variance is the cover's veil. A camera ray at the cover's top face
  picks reflection (Fresnel's ≈ 4 %) or refraction as a random branch of the Glass BSDF, and
  the veil is 40–50 % of the black's level in this cell. With camera rays forced to refract
  (the veil removed, a test only), black's σ falls from 0.0068–0.0100 to 0.0018–0.0025 in linear
  units.
- White's residual is G29.1's mechanism through the cover: 5.4 % relative noise, against 1.4 %
  with the cover removed.
- The walls' map adds little on the target. Pose 1's maps were kept and the frame was rendered
  with another seed; the map was re-gathered with another seed and the frame's seed kept. On the
  unblurred EXR, the frame's own noise is 1.5–3.7 % (white) and 4.8–10.6 % (black) per pixel, the
  map's 0.35–1.2 % and 0.95–1.9 %. Below 17 px, where the map's blotches live, the map's share
  is 0.28–0.85 % (white) and 0.07–0.57 % (black), of a total of 0.32–0.98 %. Pose 3's white
  quartile is mostly the map's (0.85 of 0.86 %); its frame includes brightly lit wall area
  (inferred from the levels, not checked by mask).
- What was tried and did not help:
  - tiles of 62.5 mm instead of 125 mm: no change;
  - walls not sampled by next-event estimation: +25 % noise, at 35 % less time, about the same
    efficiency.
- A remedy, not done here: render the veil as a separate pass (a mirror-only and a
  refraction-only render, summed). That would remove the branch's variance, about 0.4× on black
  by the measured split (inferred, not measured).

**Whiteness of the render's noise** (asked after step 1c; the estimator of
p29_real_noise.md: Immerkær's residual over the two-pixel-wide second difference / 6; 1 on white
noise):

| stage | white | black |
|---|---|---|
| canonical EXR (Blender's pixels, before the remap) | 1.03–1.07 | 0.96–1.02 |
| frame PNG without blur (remap only; canonical 826 × 598 for 720 × 540) | 0.48–0.50 | 0.45–0.51 |
| frame PNG with the cell's blur (the default; canonical 916 × 684) | 0.16–0.31 | 0.20–0.28 |
| wall seen directly (EXR) | 0.001 | |

- **The path tracer's noise is white** per canonical pixel.
- **The remap correlates it.** `remap_image_box` reads the canonical image bilinearly (one tap
  at `--supersample 1`, the default), at about one canonical pixel per frame pixel at the image
  centre. The bilinear weights then blend neighbours, and adjacent frame pixels share canonical
  pixels. A simulation of white noise through bilinear resampling gives whiteness 0.27 at a scale
  of 1.0, 0.63 at 1.15, 0.76 at 1.27 and 1.00 at 2.0 canonical pixels per frame pixel. That
  matches the 0.63–0.80 of p29_real_noise.md's rendered frames and the 0.45–0.51 here. The
  one-line choice is the render's supersampling: at `--supersample 2` the bilinear reads fall on
  nearly independent pixels (simulated 1.00), at 4× the render's pixels.
- **The blur correlates it further**, and that is not a resampling artefact. Monte Carlo noise
  lives in the radiance, and the blur is applied to the radiance, as the lens does. A real
  camera's noise is added after the lens and stays white. A render's noise is therefore
  correlated over the PSF whatever the resampling. This is one more reason to judge a render by
  its noise *before* the blur, or to drive it well under the sensor's.
- **The map makes blotches where a wall is seen directly.** The camera reads the fine map
  bilinearly, so the map's noise appears as smooth patches of the texel's size. On the wall probe
  the noise is 0.56 % per pixel, all of it below 17 px (whiteness 0.001; brute force at 16 384:
  2.8 % per pixel, white, 0.17 % below 17 px). On the target the map reaches only through a
  gather over many texels: 0.07–0.85 % below 17 px (above).

## (c) re-judged (P29 step 1d)

Three changes stand between the first measurement and this one. The fourth item, the sensor,
changes no level: the matched document keeps gain × exposure.

- **Supersampling 2 by default** (`etendue render --supersample`, the studio's final frame), from
  1. Measured without blur at 256 samples, rig6 camera 0, three captures, before the split (σ in
  DN; whiteness as above, 1 on white noise):

  | frame | ss | white σ | white whiteness | black σ | black whiteness | time, 3 frames |
  |---|---|---|---|---|---|---|
  | G29.1's covered table (levels 78 / 174 / 166 and 9 / 10 / 14 DN) | 1 | 1.34 / 2.68 / 2.50 | 0.49 / 0.61 / 0.59 | 0.17 / 0.33 / 0.32 | 0.47 / 0.52 / 0.39 | 24 s |
  | | 1.5 | 0.98 / 1.80 / 1.72 | 0.63 / 0.81 / 0.80 | 0.12 / 0.24 / 0.24 | 0.62 / 0.61 / 0.52 | 50 s |
  | | 2 | 0.82 / 1.44 / 1.37 | 0.80 / 1.03 / 1.02 | 0.10 / 0.19 / 0.20 | 0.82 / 0.80 / 0.69 | 86 s (3.6×) |
  | this cell (levels 107 / 128 / 127 and 13 / 22 / 21 DN) | 1 | 2.54 / 2.75 / 2.69 | 0.51 / 0.47 / 0.45 | 0.78 / 1.40 / 1.06 | 0.48 / 0.49 / 0.39 | 56 s |
  | | 1.5 | 1.85 / 2.04 / 2.00 | 0.64 / 0.65 / 0.63 | 0.57 / 1.00 / 0.81 | 0.62 / 0.61 / 0.61 | 89 s |
  | | 2 | 1.56 / 1.72 / 1.69 | 0.83 / 0.83 / 0.81 | 0.48 / 0.85 / 0.67 | 0.77 / 0.78 / 0.74 | 136 s (2.4×) |

  The masks are ss 1's quartiles, eroded by 2 px, for every row; the times include Blender's
  start and, in the cell, the gathers. The criterion asked of this step was whiteness ≥ 0.9 at
  less than about 4× the time; 2 is adopted as the best trade-off, though it reaches 0.9 only on
  the table's white (0.69–1.03). What is left is the remap's 2 × 2 box taps, which overlap
  between neighbouring pixels at 2 (a simulation of aligned white noise: 0.60 at 2 with the taps,
  1.02 at 3, white at 2 with one tap). Three would be white at about 9× the time of 1. A replay
  without blur keeps 1, as its gates (R1, T1, P1) were measured.
- **The cover's camera rays split.** A camera ray at a polished cover is no longer a random
  branch of the Glass BSDF. Blender renders a second view layer, `EtendueVeil`, in which camera
  rays at the cover take only the mirror, weighted by Fresnel's `F` (Glossy, sharp), everything
  that is not a cover is a holdout and the world is black to camera rays; the scene's own layer
  takes only the refraction, weighted by `1 − F`. An Attribute node of the view layer
  (`etendue_camera_branch`) picks the branch; a rough (anti-glare) top is sampled whole in the
  scene's layer and held out of the veil's. etendue-synth's `read_exr_combined` sums the view
  layers' Combined passes. It applies under next-event cover light (the default), not to the
  caustic reference. (b) re-run on the split (256 samples, seeds 0 and 1, supersampling 1, against
  the same 16 384-sample reference):

  | level | error before | error, split |
  |---|---|---|
  | target white, poses 1/2/3 | −0.51 / −0.06 / +0.00 % | −0.51 / −0.06 / +0.00 % |
  | target black | +0.13 / +0.34 / +0.29 % | +0.10 / +0.34 / +0.29 % |
  | wall seen directly | +0.41 / +0.22 / +0.38 % | +0.40 / +0.22 / +0.38 % |
  | ceiling seen directly | −0.81 / −0.76 / −0.81 % | **−0.82** / −0.76 / −0.80 % |
  | veil | +0.00 / +0.08 / +0.12 % | −0.07 / +0.08 / +0.13 % |

  **(b) PASS as before**, worst −0.82 %. Per canonical pixel (unblurred EXR, two seeds) the noise
  fell from 3.7 / 3.2 / 2.0 % to 3.2 / 2.7 / 1.8 % on white and from 10.6 / 8.8 / 5.0 % to
  8.1 / 7.6 / 3.5 % on black. The veil's layer alone carries 0.7–0.8 % (white) and 1.1–3.3 %
  (black); the rest is the scene's layer. This is less than the 0.4× on black inferred above
  from a render with camera rays forced to refract; what remains in the scene's layer is not
  identified here. The split adds about a quarter to a frame's time on G29.1's table frames
  (8 → 10 s at supersampling 1) and little in this cell.
- **Blur with a derived margin.** A document that states no `margin_px` gets 32 px, or the
  farthest the blur could reach at any capture when that is more. The cell's documents state
  none; their frames' margin is the default, so the canonical size is unchanged (1832 × 1368 at
  supersampling 2).
- **The measured sensor** (p29_real_noise.md): the six-camera documents take K = 0.028 DN/e⁻ at
  8 bits, read noise 7.5 e⁻, black 0, and the exposure × 0.277, so the DN levels are the same.
  The noise-free 16-bit variant takes K × 64.

Measured as (c) was: two seeds of the noise-free 16-bit frame at 256 samples with all of the
above (blur on, as the documents state it), rig6 camera 0, the top and bottom quartiles of the
two seeds' mean, σ = std((a − b)/√2), levels in DN at the 8-bit scale.

| pose | white: level, render σ | / real six | / real three | / template | black: level, render σ | / real six | / real three | / template |
|---|---|---|---|---|---|---|---|---|
| 1 | 89.3 DN, 0.60 | 0.37 | 0.20 | 0.72 | 17.6 DN, 0.20 | 0.25 | 0.13 | 0.53 |
| 2 | 124.2 DN, 0.75 | 0.39 | 0.21 | 0.77 | 28.6 DN, 0.35 | 0.36 | 0.19 | 0.75 |
| 3 | 117.1 DN, 0.54 | 0.29 | 0.16 | 0.56 | 40.3 DN, 0.42 | 0.38 | 0.20 | 0.76 |

- **PASS as restated:** 0.25–0.39× the six-camera cameras' σ, against 0.46×. The image's total
  noise is then at most 1.07× the real camera's (√(1 + 0.39²)).
- **FAIL as first set:** 0.53–0.77× the template's σ, against 0.33×.
- Before step 1d the render's σ was 0.99 / 1.32 / 0.87 DN (white) and 0.55 / 0.74 / 0.93 DN
  (black); now 0.60 / 0.75 / 0.54 and 0.20 / 0.35 / 0.42.
- The noise in these frames is still not white (whiteness 0.40–0.44, 0.13 on pose 1's white):
  the blur correlates it, as measured above, whatever the supersampling.
- **Time:** the gather 9 s a pose, a frame 57–66 s after it (canonical 1832 × 1368 at
  supersampling 2, the split, the blur), against 9–15 s at supersampling 1 before.

## Reuse across poses (measured, not used)

Poses 2 and 3 rendered with pose 1's maps (the robot moved, the maps not re-gathered), against
their own maps, on the unblurred EXR (two seeds each, camera 0, target quartiles):

| | white | black |
|---|---|---|
| pose 2 with pose 1's maps | −0.86 % | −0.49 % |
| pose 3 with pose 1's maps | +0.32 % | +0.55 % |
| pose 1 (its own maps; control) | +0.00 % | −0.00 % |

The levels move by up to 0.9 %, and all of it is bias: the robot changes the walls' light by
that much between these poses. That is within the gate, but it is pose-dependent and would add
to the method's own −0.8 %, so the gather is redone at every pose. Reuse across the cameras of
one pose is exact (one scene) and is what the render does.

## The public example and the time

`examples/white_cell_ur5e` at the studio's final 256 samples, a picture render, seeds 0 and 1,
before (path traced) and after (final gather):

| | per-pixel noise, bright / dark quartile (EXR, two seeds) | time for 3 poses (canonical 1320 × 1056) |
|---|---|---|
| before: path traced | 10.5–11.7 % / 11.9–14.7 % | 88–93 s (24–33 s an image) |
| after: final gather | 0.41–1.19 % / 1.46–2.15 % | 77–78 s (gather 9.6–10.3 s, image 13–14 s after it) |

- The noise falls 7–27×, and the time falls slightly.
- The levels agree within the brute-force render's own noise. The quartiles were taken on the
  final-gather mean, smoothed, because selecting on a noisy image biases its quartiles. Bright:
  −0.64 to +0.60 %; dark: +0.03 to +2.86 %; whole frame: +0.27 to +1.36 %.

**With step 1d's defaults** (the studio's final frame, 256 samples, supersampling 2, final
gather, the split, blur with its derived margin). The example has no photometric document; this
one was used (not committed): the six-camera rig's measured readout on a 1280 × 1024, 6.9 µm
sensor (full well 9 100 e⁻, read noise 7.5 e⁻, peak QE 0.68, K 0.028 DN/e⁻ at 8 bits, black 0),
525 nm, transmission 0.9, the camera's optics 16 mm at f/4 focused at 0.45 m, `blur.cam {}`, and
a fixed exposure of 1.7 ms (what an automatic exposure at fill 0.7 chose). Two seeds of its
noise-free 16-bit variant; the card (white 0.8 under a clear 1.55 mm cover, uniform: no black)
and the walls seen directly, told apart by the seed difference's fine-scale energy (eroded 20 px):

| pose | card: level, render σ | / real six | / real three | walls: level, render σ | / real six |
|---|---|---|---|---|---|
| 1 | 90.9 DN, 0.96 | 0.58 | 0.31 | 81.3 DN, 0.15 | 0.10 |
| 2 | 93.6 DN, 1.01 | 0.60 | 0.33 | 149.2 DN, 0.65 | 0.31 |
| 3 | 103.0 DN, 1.08 | 0.62 | 0.33 | 114.0 DN, 0.43 | 0.24 |

- The card is **0.58–0.62×** the six-camera cameras' σ: above the restated 0.46× that G29.1 and
  G29.2 judge their frames by (this example is not gated). At 1/√spp, 0.46× would take about
  470 samples per pixel. The walls' noise is the map's blotches (smooth, large-scale).
- **Time:** 213–214 s for three poses, Blender's start included: the gather 8.7 s a pose, a frame
  53–65 s after it (canonical 2776 × 2248). Before step 1d: 77–78 s (a picture render at
  supersampling 1, canonical 1320 × 1056, no blur).

(d) Times on the furnished cell (M4 Pro, one Blender at a time):

| | per pose |
|---|---|
| gather (15.6 mm maps) | 9.6–16.7 s, median 11 s (first version, 62.5 mm coarse: 5.3–5.9 s) |
| one 720 × 540 frame after it (canonical 826 × 598 to 916 × 684) | 9–15 s |
| a wall or ceiling probe (160 × 120) | 1–3 s |
| total, gather and one frame | 20–28 s |
| brute force, 256 samples (g28_white_cell.md) | 4.3 s an image, 20× the noise |
| brute force, 8 192 samples, 3 cameras | 865–976 s a pose |

Six cameras of a pose share one gather.
