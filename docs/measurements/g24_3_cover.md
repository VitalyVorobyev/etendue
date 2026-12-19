# G24.3: the target cover, rendered

- **Gate G24.3** (P24c), set before measuring:
  - **(i)** dots under a 1.6 mm clear cover of n = 1.5, seen at about 0°, 30° and 50° incidence:
    the image shift the cover causes, measured in Blender renders, against the shift the ground
    truth predicts (`etendue_synth::gt::seen_through`, which is calibration-rs's
    `TargetCover::exit_point` with the entrance pupil as the eye): **≤ 0.05 px** for every dot.
  - **(ii)** a covered black target mirrors a light: its reflectance against one air–glass
    interface's `F0(1.5) = 0.04`, **within 10 %**.
- **Result: PASS on both.**
  - (i): worst 0.0261 px at 1024 samples per pixel and **0.0303 px at 256, which passes too**.
    The earlier residual of about 0.03 px at 50° was the drawing of the dots, 10 µm off the
    ground truth's plane, not the edge estimator (note 3).
  - (ii): 0.04000 ± 0.00001 against 0.04000 (+0.01 %).
- Measured: 2026-12-11, on etendue commit `a2e93c3` (branch `p24c/light-table-render`),
  calibration-rs 1.1.0, Blender 5.2.2 (Cycles, Metal, Apple M4 Pro), with Cycles' adaptive
  sampling off. (ii) was measured on commit `6d1b4d7`; nothing it renders has changed since.
  Before the fix (note 3), on `6d1b4d7`, (i) gave 0.0475 px at 1024 samples and 0.0513 px at
  256 (FAIL); the first run (commit `73bc2b6`, adaptive sampling on) gave 0.0494 px.

## Procedure

```bash
cargo test --release -p etendue-cli --test g24_3_cover -- --ignored --nocapture --test-threads 1
```

`ETENDUE_G24_REUSE=1` measures the EXRs of an earlier run; `ETENDUE_G24_SAMPLES` overrides the
samples per pixel. Both parts build render jobs (version 5) by hand, rendered on the GPU (Metal),
seed 0, with the photometric settings (caustics on, `blur_glossy` 0, clamps off, 32 bounces,
adaptive sampling off).

### (i) The shift

- **Target:** 7 × 5 dark dots (reflectance 0.04), 12 mm apart, 2.5 mm radius, in the middle of
  200 × 160 mm white paper (0.8). The dots are measured ink, drawn as a ring grid's rings are:
  on `z = 0`, where the ground truth puts their centres, with the paper 1 µm below (note 3). One copy has a `clear` cover of 1.6 mm, n = 1.5; one has none.
- **Scene:** a canonical pinhole, f = 2400 px, 1280 × 1024, at the origin looking up +Z; the
  target 0.25 m up, facing it, turned about y by 0°, 30° and 50°. The scene is lit only by a
  uniform white environment (`ambient = 1`). The covered and the bare target are rendered in
  separate shots; the other one is parked 10 m behind the camera. 1024 samples per pixel.
- **Prediction:** each dot centre's pixel through the cover (the ground truth's) minus its bare
  pixel (calibration-rs `project_point_c`).
- **Measurement:** an edge fit, not a centroid. For each dot, 2048 points of its rim are mapped
  into the image: through the cover by `exit_point` for the covered render, directly for the
  bare one. Along 360 rays from the predicted centre, the image's half-way crossing between ink
  (0.2–0.56 of the predicted radius) and paper (3–5.7 px outside the rim) is found by bilinear
  sampling in 0.05 px steps. A least-squares translation `d` with
  `R_img(φ) − R(φ) ≈ d · (cos φ, sin φ)` then gives each image's offset from its prediction.
  The measured shift is the predicted shift plus `offset(covered) − offset(bare)`. The rendering
  bias common to both images cancels.

### (ii) One interface

- An annular emitter (r 20–100 mm, radiance 1) at z = 0 facing up, and a camera 5 mm below its
  centre looking up (f = 1200 px, 1024²). A 200 × 200 mm target 300 mm above faces down, with
  black pattern (both reflectances 0) under the same clear cover. No ambient; 256 samples.
- The pixels whose ray, reflected at the cover's top face, lands at least 10 mm inside the ring
  band; incidence there is 2–9.5°, where Fresnel's reflectance is within 1e-4 of `F0`. The
  reflectance is their mean radiance over the emitter's.

## Result

```text
G24.3 (i): 0.0016 m cover, n = 1.5, 1024 samples/px, 35 dots
    θ ° mean shift px  max shift px    RMS err    max err  RMS cover   RMS bare        mean cover         mean bare
      0         0.568         0.903     0.0109     0.0179     0.0072     0.0070 (+0.0002, +0.0003) (-0.0004, -0.0000)
     30         3.000         3.643     0.0142     0.0261     0.0082     0.0075 (-0.0040, +0.0005) (+0.0059, +0.0001)
     50         5.920         6.196     0.0150     0.0259     0.0137     0.0063 (+0.0040, +0.0001) (+0.0042, -0.0001)
  worst 0.0261 px (gate 0.05 px): PASS

G24.3 (i): 0.0016 m cover, n = 1.5, 256 samples/px, 35 dots
    θ ° mean shift px  max shift px    RMS err    max err  RMS cover   RMS bare        mean cover         mean bare
      0         0.568         0.903     0.0116     0.0241     0.0083     0.0076 (+0.0008, +0.0004) (-0.0007, -0.0000)
     30         3.000         3.643     0.0147     0.0274     0.0095     0.0078 (-0.0034, +0.0005) (+0.0059, -0.0000)
     50         5.920         6.196     0.0175     0.0303     0.0162     0.0065 (+0.0042, +0.0017) (+0.0041, -0.0001)
  worst 0.0303 px (gate 0.05 px): PASS

G24.3 (ii): 256 samples/px; ring image 89884 px: reflectance 0.04000 ± 0.00001 (F0 = 0.04000, +0.01%);
the hole's image 2828 px: 0.00e0
```

At 0° the shift is not zero: the camera's rays reach the off-axis dots obliquely (up to 10°).
"RMS cover" and "RMS bare" are each image's own offset from its exact prediction (the dot's rim
mapped through the cover, or directly); "mean cover" and "mean bare" are their means, in pixels.

## Notes

1. **One interface, as the model says.** The cover is a glass slab whose bottom face is in
   optical contact with the pattern (Blender: the slab is open at the bottom, and the pattern's
   material is inside the glass). A closed slab adds a glass–air face below. That doubles the
   reflection (another 0.037) and shifts the features by the air gap. (ii) reads 0.0400, so
   there is one face.
2. **Why an edge, not a centroid.** Under the cover, the paper within a few millimetres of a dot
   is darker. A dot absorbs the light that total internal reflection traps in the glass, which
   would otherwise come back down 2 t tan θc away. An ink-weighted centroid counts this halo as
   ink, and at 50° it moved the centroids up to 0.33 px. The light entering the slab's sides
   also grades the paper near its edges, which is why the paper is much larger than the dots.
   The edge fit reads the dot's rim only, and compares each image with its own prediction.
3. **The residual at 50° was the drawing.** Before this fix the dots were disks drawn
   `DISC_LIFT_M` = 10 µm above the paper (so that they are not coplanar with it), while the
   ground truth puts their centres on `z = 0`. The worst error was 0.0475 px at 1024 samples and
   0.0513 px at 256 (FAIL). Each image was off its own prediction along the tilt (x), growing
   with obliquity: the bare one by 0.045 px RMS at 50° (0.022 at 30°), the covered one by
   −0.021 px mean. This record first put it down to the edge estimator. It was not: two
   drawing effects, both ∝ sin θ, caused it.
   - **Ink above its point.** A mark δ above the plane images displaced by δ·sin θ·f/Z: 0.074 px
     at 50° for δ = 10 µm here (f/Z = 9600 px/m). Under the cover the displacement is about
     half, as the glass bends the ray toward the normal.
   - **Paper below the ink.** With the dots moved onto `z = 0` and the paper 10 µm below them,
     the offsets reversed: bare +0.048 px and covered +0.024 px at 50°, and the gate still
     failed (0.0542 px). An oblique ray that passes just outside a dot's near edge lands on
     paper under the dot's overhang, which the dot shades from the light. That band is
     δ·sin θ·f/Z wide, and the edge fit read about half of it as ink.
   - **The fix.** Measured ink (ring-grid rings, these dots) lies exactly on `z = 0`, and the
     paper under it 1 µm below (`target_mesh::PAPER_DROP_M`): the band is then 0.007 px wide.
     Both images now sit within 0.006 px of their predictions on average at every angle, and
     the gate passes at 256 samples. 1 µm is 30 single-precision ulps of a coordinate 0.25 m
     from the origin and 4 at 2 m, so the paper does not fight the ink.
   - **Legacy disks are unchanged.** Disk marks that are not measured points (codes,
     orientation dots) keep their 10 µm lift, so the renders of earlier targets are
     bit-identical.

   | Dots drawn | Samples | Mean offset, bare, 30° / 50° | Mean offset, covered, 30° / 50° | Worst error |
   |---|---|---|---|---|
   | 10 µm above the paper, the paper on `z = 0` (before) | 1024 | 0.022 / 0.045 px RMS | −0.021 / −0.021 px | 0.0475 px |
   | on `z = 0`, the paper 10 µm below | 1024 | +0.030 / +0.048 px | +0.010 / +0.024 px | 0.0542 px (FAIL) |
   | on `z = 0`, the paper 1 µm below (now) | 1024 | +0.006 / +0.004 px | −0.004 / +0.004 px | 0.0261 px |
   | on `z = 0`, the paper 1 µm below (now) | 256 | +0.006 / +0.004 px | −0.003 / +0.004 px | 0.0303 px |

   The first run printed only the RMS of the bare image's offsets, not their mean.
4. **Small lights through a cover.** This gate lights the paper with the environment on purpose.
   A pattern under glass lit by an emissive mesh (an annular table) gets light only along
   refracted paths, which Cycles finds by BSDF sampling alone (no next-event estimation through a
   refractive surface). How fast that converges is the characterisation below.
5. **The example, end to end** (characterisation, no gate). The ground truth of
   `examples/ringgrid_cover_ur5e` has 9 captures and 700 visible ring centres. It was rendered
   with `--ambient 0`. calibration-rs's ring-grid detector (`dataset_runner::detect_target`,
   ringgrid 0.19) was run on each view (`ETENDUE_RINGGRID_DATASET`, `tests/ringgrid_print.rs`).
   "Outermost" are the markers whose centres lie within a pitch of the print's edge.

   Before the fix, the ring grid was drawn without paper around it. Its outer rings bordered the
   background, and the cover's slab ended at the print's edge, so its polished sides were about
   1 mm from the outermost rings' ink. The rings were also 10 µm above the plane (note 3):

   | Render (before) | Markers found | RMS vs GT | Worst | Outermost: RMS, worst |
   |---|---|---|---|---|
   | without the cover, 30–80 mm ring, 64 samples | 675 / 700 | 0.115 px | 0.314 px | |
   | with the cover, 30–80 mm ring, 64 samples | 0 / 700 | n/a | n/a | |
   | with the cover, 30–80 mm ring, 1024 samples | 529 / 700 | 0.300 px | 2.117 px | |
   | with the cover, 125–350 mm ring, 256 samples | 654 / 700 | 0.174 px | 1.661 px | |
   | with the cover, 125–350 mm ring, 1024 samples (commit `ef6d24d`) | 672 / 700 | 0.171 px | 1.980 px | 0.277 px, 1.980 px |

   Now a ring grid is drawn on paper that reaches at least half a pitch past its ink (here 4 mm)
   and, under a cover, at least three cover thicknesses (here 4.8 mm). The slab covers all of
   the paper. Its rings lie on the plane, with the paper 1 µm below:

   | Render (now) | Markers found | RMS vs GT | Worst | Outermost: RMS, worst |
   |---|---|---|---|---|
   | without the cover, 125–350 mm ring, 64 samples | 687 / 700 | 0.101 px | 0.335 px | 0.120 px, 0.335 px |
   | with the cover, 125–350 mm ring, 256 samples | 674 / 700 | 0.150 px | 1.909 px | 0.196 px, 1.909 px |
   | with the cover, 125–350 mm ring, 1024 samples | 684 / 700 | 0.110 px | 0.462 px | 0.126 px, 0.262 px |

   - **The slab's sides caused the 1–2 px markers.** At 1024 samples the worst marker went from
     1.980 px to 0.462 px. The outermost markers went from 0.277 px RMS to 0.126 px, about what
     they are without a cover (0.120 px). Before the fix, every marker worse than 0.5 px was an
     outermost one.
   - **At 256 samples one outermost marker is still at 1.9 px.** Two others are at 0.6 and
     1.5 px, and the 1.5 px one is an interior marker. This is noise, not geometry: at 1024
     samples no marker is worse than 0.46 px. The
     1.661 px of the earlier 256-sample row was the same kind of outlier.

   **The example's light was changed** from a 30–80 mm ring to the table's 125–350 mm, at the
   same 4 W. The small ring, 0.6 m from the board, subtends about 1/19 of the large one's solid
   angle. Light reaches the covered pattern only when a BSDF-sampled ray happens to hit the
   emitter, so the small ring is the worst case, not a typical one. At 64 samples it left the
   pattern as pure noise. A default that makes covers look unusable is misleading.

   The covered ground truth calibrated with `etendue calibrate` without a cover model reprojects
   at 0.001 px. calibration-rs's dataset has no `target_cover` yet. The calibration still
   misses the truth: cx by 0.14 px and the hand-eye by 0.18 mm and 0.016°. The pinhole and the
   poses absorb the cover.

## Characterisation: a covered ring grid over the light table

No threshold. How fast a covered pattern converges when the light table is its only light,
against the same board bare. It is measured on the cell this phase is for. Re-run on commit
`a2e93c3` with the ring grid drawn as notes 3 and 5 describe; the first run was on `2c3d68c`.

```bash
cargo test --release -p etendue-cli --test g24_3_convergence -- --ignored --nocapture
```

- **Table:** an annulus of 125–350 mm at z = 0, emitting +Z (radiance 1), ambient 0. One
  camera at its centre, looking up.
- **Board:** a coded ring grid, ringgrid's proportions: pitch 8 mm, 9 rows × 10, outer radius
  4.8 mm, inner 3.2 mm, ring width 1.152 mm. That is 135 × 107 mm of print with 85 markers, on
  paper 4.8 mm wider on every side (three cover thicknesses), which the cover spans. It faces
  down, parallel to the table at h = 50, 175 and 300 mm, and also tilted 24° at 175 mm.
- **Camera:** a canonical pinhole at 720 × 540, its focal length chosen so the board is about
  610 px wide (f = 225, 787 and 1350 px). GPU, adaptive sampling off.
- **Surface:** white 0.20 and black 0.025 under a specular front of n = 1.57 with a 15° lobe.
  The board is rendered bare, under a clear 1.6 mm cover of n = 1.5, and under the same cover
  with a 15° anti-glare finish.
- **Noise W / B:** the relative Monte Carlo noise per pixel, `√(mean((x₀ − x₁)²) / 2) / mean(x)`,
  from two seeds. It is taken over the pixels whose ray (refracted by the cover) reaches white
  paper more than 1 mm from any marker's ink (W), and over those reaching the markers' inner and
  outer ink rings, 0.25 mm inside their edges (B). Pixels whose mirror ray off the top face,
  widened by 15°, reaches the table are left out.
- **Found / RMS:** calibration-rs's ring-grid detector on the seed-0 image, exposed so the white
  patch is 180 DN of 255 and clipped. Markers found are counted against those whose
  ground-truth pixel (`seen_through`, then the projection) is in the image. RMS is their
  distance from the ground truth.
- **Sat:** the share of the whole image at 255, mostly the table's mirror image.
- **s/frame:** the interval between two frames' completion in one Blender run (Metal, M4 Pro).

```text
  cover     pose       spp  noise W  noise B   W px   B px     found   RMS px  sat % s/frame
  bare      h050        64    11.8%    17.1%  39796  35416   61/85      0.084  37.34    0.75
  bare      h175        64     5.4%     8.2%  21436  18444   85/85      0.051   8.34    0.76
  bare      h300        64     3.0%     5.5%   8212   5940   85/85      0.042   0.21    0.79
  bare      h175t24     64     6.7%     9.7%  18918   8928   83/85      0.159   5.93    0.75
  clear     h050        64    74.5%   137.0%  42984  38132    0/85        NaN  45.11    0.99
  clear     h175        64    31.3%    62.5%  21948  19152   85/85      0.188  24.73    0.89
  clear     h300        64    33.0%    65.8%   8432   6084   84/85      0.335  25.29    0.92
  clear     h175t24     64    32.7%    67.4%  19398   9114   36/85      0.359  29.26    0.90
  antiglare h050        64    54.1%    65.3%  42984  38132    0/85        NaN  47.92    1.32
  antiglare h175        64    29.1%    38.7%  21948  19152   85/85      0.264  23.13    1.26
  antiglare h300        64    28.7%    29.7%   8432   6084   85/85      0.255  18.61    1.27
  antiglare h175t24     64    29.3%    38.3%  19398   9114   74/85      0.446  19.23    1.23
  bare      h050       256     5.0%     6.9%  39796  35416   61/85      0.329  37.40    2.25
  bare      h175       256     2.2%     3.5%  21436  18444   85/85      0.042   7.99    2.25
  bare      h300       256     1.3%     2.1%   8212   5940   85/85      0.042   0.00    2.28
  bare      h175t24    256     2.7%     4.0%  18918   8928   83/85      0.139   3.89    2.23
  clear     h050       256    36.0%    68.5%  42984  38132   61/85      0.244  37.78    2.93
  clear     h175       256    14.9%    31.0%  21948  19152   85/85      0.091  21.50    2.73
  clear     h300       256    16.1%    32.3%   8432   6084   85/85      0.118  21.17    2.77
  clear     h175t24    256    15.8%    33.7%  19398   9114   75/85      0.308  25.17    2.66
  antiglare h050       256    26.4%    28.6%  42984  38132   56/85      0.354  47.40    4.38
  antiglare h175       256    14.0%    18.8%  21948  19152   85/85      0.082  22.32    4.05
  antiglare h300       256    13.8%    14.1%   8432   6084   85/85      0.078  15.76    4.20
  antiglare h175t24    256    14.4%    19.0%  19398   9114   81/85      0.221  17.73    4.10
  bare      h050      1024     1.9%     2.4%  39796  35416   61/85      0.053  37.32    7.78
  bare      h175      1024     0.8%     1.2%  21436  18444   85/85      0.043   7.75    7.95
  bare      h300      1024     0.4%     0.8%   8212   5940   85/85      0.042   0.00    7.91
  bare      h175t24   1024     1.1%     1.5%  18918   8928   83/85      0.134   3.15    7.53
  clear     h050      1024    17.7%    34.2%  42984  38132   61/85      0.073  33.49   10.40
  clear     h175      1024     7.3%    15.4%  21948  19152   85/85      0.076  21.07    9.34
  clear     h300      1024     8.1%    16.1%   8432   6084   85/85      0.072  20.87   10.97
  clear     h175t24   1024     7.8%    16.6%  19398   9114   76/85      0.203  24.78   11.01
  antiglare h050      1024    12.9%    12.2%  42984  38132   55/85      0.150  47.03   18.57
  antiglare h175      1024     7.0%     9.2%  21948  19152   85/85      0.051  22.27   17.74
  antiglare h300      1024     7.0%     7.0%   8432   6084   85/85      0.048  15.23   17.72
  antiglare h175t24   1024     7.1%     9.0%  19398   9114   83/85      0.181  18.20   16.04
```

### What it shows

- **A cover costs 4–10× the noise at equal samples.** At h175 and 1024 samples the white paper
  is at 0.8 % bare, 7.3 % under a clear cover and 7.0 % under an anti-glare one. The covered
  noise falls as 1/√spp (31 → 15 → 7.3 %). The bare target's falls faster (5.4 → 2.2 → 0.8 %);
  Cycles' low-discrepancy sampling helps where next-event estimation reaches the light.
- **The big table is far kinder than a small ring.** Covered boards at h175 and h300 are
  detected at 64 samples already: 84–85 of 85 markers, clear or anti-glare. The detector's RMS
  against the ground truth falls from 0.19–0.34 px at 64 samples to 0.05–0.08 px at 1024.
- **Glare, not noise, costs markers at h050 and at the tilt.** The table's mirror image fills
  a third to a half of the image at h050, in the bare board's specular front as well as in a
  cover. The bare board loses 24 of 85 markers at h050 at any sample count. Clear covers lose
  more than anti-glare ones (tilted: 76 vs 83 of 85 at 1024 samples). This is the cell's
  optics, not the renderer.
- **Before the paper margin** (note 5), the slab ended at the print's edge. Clear covers then
  found 69–77 of 85 markers at h175 and h300, against 84–85 now. At 1024 samples their RMS was
  0.08–0.14 px, against 0.07–0.08 px now. The noise columns are unchanged. The saturated share
  is larger now (21 % instead of 11 % clear at h175), because the wider paper and slab mirror
  more of the table.
- **The time** is 6.5 s per 720 × 540 frame at 1024 samples bare, 8 s clear and 12 s
  anti-glare, from the first run. The re-run's times are 15–45 % longer because a release build
  ran beside it. Since adaptive sampling was turned off, the samples asked for are the samples
  taken. The first run, with it on, stopped the bare target at 3.4 % (h175) from 256 samples up.

### Render noise against the sensor's own

A sensor's shot noise sets the floor a render need not go below. At the working point, white
at 70 % of a 33 000 e⁻ full well is 23 100 e⁻, **0.66 %** relative. Black is 1/8 of it at
these reflectances (2 890 e⁻), **1.86 %**. The table gives the samples per pixel at which the
render's noise at h175 falls below the sensor's, extrapolated as 1/√spp from the 1024-sample
row, and the frame time at that count (720 × 540, M4 Pro GPU, scaled from 1024 samples):

| h175 | render noise at 1024 (W / B) | spp for W < 0.66 % | frame time | spp for B < 1.86 % | frame time |
|---|---|---|---|---|---|
| bare | 0.8 % / 1.2 % | about 1 500 | about 10 s | below 1 024 (about 430) | under 6.5 s |
| clear | 7.3 % / 15.4 % | about 126 000 | about 17 min | about 70 000 | about 9 min |
| anti-glare | 7.0 % / 9.2 % | about 116 000 | about 23 min | about 25 000 | about 5 min |

Below these counts the image's noise is the renderer's, not the sensor's.

- A bare target is sensor-limited at about 1 500 samples. The bare extrapolation is
  conservative, since its noise fell faster than 1/√spp.
- A covered one needs about 10⁵ samples per camera pixel.
- Supersampling does not change the count. A camera pixel averages `s²` render pixels, so the
  samples per camera pixel are what count, and the time per camera pixel is the same.
- A full IMX174 frame (1920 × 1200) has 5.9× the pixels: about 1.6 h (clear) and 2.3 h
  (anti-glare) per frame.

### Recommendation on the caustic path

- **Detection-grade datasets need no workaround on the big table.** These are images where the
  features matter, not the photometry. 256–1024 samples find every marker that glare does not
  hide, at 0.05–0.08 px from the ground truth (h175 and h300).
- **Sensor-noise-limited images under a cover are 10⁵ samples per pixel away.** Getting there
  needs a change to how the light reaches the pattern. The recommended first step:
  - **The method.** A cover that is transparent to shadow rays (`visible_shadow` off), with
    refractive caustics off. Camera rays still refract at the top face, so the geometry (G24.3
    (i)) is unchanged. The pattern is lit by next-event estimation straight through the slab,
    and converges like the bare board.
  - **The bias.** The illumination misses the top face's Fresnel transmittance: about 4 % at
    normal incidence for n = 1.5, more at grazing, which a 0.96 factor on the light corrects to
    first order. It also misses the slab's lateral shift of the light's direction (≤ t·tan θ, a
    few millimetres on a 0.7 m table) and the internal-reflection halo.
  - **Gating it.** Against this unbiased path at high samples: the mean radiance per patch
    within a few percent, G24.3 (i) unchanged.
- **MNEE, second.** Cycles' manifold next-event estimation needs light objects. The annulus
  would be a disc light minus a disc light of negative strength. Whether MNEE handles a large
  area light and a negative one is unverified, so it is the second option.
- **Keep the unbiased path.** It stays the reference, for the photometric gates.
- **Built in P29 step 1a** ([g29_1_cover_shadow.md](g29_1_cover_shadow.md)), with the transmittance
  `T(θ)/n²` exact rather than a 0.96 factor, the internal reflection kept as a mirror, the sides
  refracting and the pattern's specular layer remapped; the caustic path stays, as
  `render.cover_light = "caustic"`.

## End to end with the photometric sensor (P24c-1 with P24c-2)

One render that uses the light table, the cover and `etendue render --photometric` together.
Characterisation, no gate. Measured 2026-12-11 on commit `a2e93c3`, with the ring grid drawn as
note 3 and note 5 describe. The first run, on commit `2c3d68c`, gave the same exposure within
2 % and the same markers (85/85, RMS 0.068 px, worst 0.161 px).

- **Cell:**
  - **Table:** the 125–350 mm table at z = 0, 20 W (radiance 18.9 W/(m²·sr)).
  - **Camera:** the library's IMX174 + Kowa LM25HC (f/4, focused at 0.5 m, 1936 × 1216,
    5.86 µm), 0.2 m below the table's centre, looking up through its hole.
  - **Board:** the coded ring grid of the characterisation above, 0.3 m above the table (0.5 m
    from the camera), facing down. Surface white 0.20 and black 0.025, specular n = 1.57 with a
    15° lobe, under a clear 1.6 mm cover of n = 1.5.
  - **Robot:** none; one capture.
- **Command:** `etendue gt`, then `etendue render --samples 256 --ambient 0 --photometric p.json`.
  `p.json` holds the library's `imx174.json` sensor, `wavelength_nm` 405, `lens_transmission`
  0.9, `{"type": "auto", "fill": 0.7, "min_s": 1e-5, "max_s": 0.1}`, `bits` 8, `prnu` 0.01.
  Then calibration-rs's ring-grid detector on the PNG
  (`ETENDUE_RINGGRID_DATASET`, `tests/ringgrid_print.rs`).

| Quantity | Value |
|---|---|
| exposure chosen (auto, not clamped) | 10.66 ms |
| radiance it was set from (99.9th percentile) | 1.607 W/(m²·sr): the table's mirror image in the board's corners |
| QE at 405 nm, working f-number | 0.471, 4.22 |
| electrons per unit radiance, darkest falloff | 13 939 e⁻, 0.883 |
| saturated share of the image | 0 % |
| markers found | 85 / 85 |
| RMS against the ground truth (worst) | 0.068 px (0.203 px) |
| wall time, Blender start to PNG | 12.2 s (M4 Pro GPU) |

The automatic exposure is set by the glare: the brightest 0.1 % of the image is the table seen in
the cover at the board's corners, so the paper sits well below the 70 % fill. Saturation is 0 %.
At 256 samples the render's noise on the covered paper is far above the sensor's. It was not
measured in this cell; the characterisation's comparable case reads 15 % per render pixel. The detector still finds every marker, within 0.07 px RMS of
the ground truth seen through the cover.
