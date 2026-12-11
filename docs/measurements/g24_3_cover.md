# G24.3: the target cover, rendered

- **Gate G24.3** (P24c), set before measuring:
  - **(i)** dots under a 1.6 mm clear cover of n = 1.5, seen at about 0°, 30° and 50° incidence:
    the image shift the cover causes, measured in Blender renders, against the shift the ground
    truth predicts (`etendue_synth::gt::seen_through`, which is calibration-rs's
    `TargetCover::exit_point` with the entrance pupil as the eye): **≤ 0.05 px** for every dot.
  - **(ii)** a covered black target mirrors a light: its reflectance against one air–glass
    interface's `F0(1.5) = 0.04`, **within 10 %**.
- **Result: PASS on both.**
  - (i): worst 0.0494 px (50°) at 1024 samples per pixel. This passes by 0.0006 px. At 256 samples
    the same measurement gives 0.0513 px at 50° and fails; see note 3.
  - (ii): 0.04000 ± 0.00001 against 0.04000 (+0.01 %).
- Measured: 2026-12-11, on etendue commit `73bc2b6` (branch `p24c/light-table-render`), calibration-rs
  1.1.0, Blender 5.2.2 (Cycles, Metal, Apple M4 Pro).

## Procedure

```bash
cargo test --release -p etendue-cli --test g24_3_cover -- --ignored --nocapture --test-threads 1
```

`ETENDUE_G24_REUSE=1` measures the EXRs of an earlier run; `ETENDUE_G24_SAMPLES` overrides the
samples per pixel. Both parts build render jobs (version 5) by hand, rendered on the GPU (Metal),
seed 0, with the photometric settings (caustics on, `blur_glossy` 0, clamps off, 32 bounces).

### (i) The shift

- **Target:** 7 × 5 dark dots (reflectance 0.04), 12 mm apart, 2.5 mm radius, in the middle of
  200 × 160 mm white paper (0.8). One copy has a `clear` cover of 1.6 mm, n = 1.5; one has none.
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
    θ °  mean shift px  max shift px    RMS err    max err
      0          0.568         0.903     0.0127     0.0234
     30          3.000         3.643     0.0107     0.0174
     50          5.920         6.196     0.0275     0.0494
  worst 0.0494 px (gate 0.05 px): PASS

G24.3 (ii): 256 samples/px; ring image 89884 px: reflectance 0.04000 ± 0.00001 (F0 = 0.04000, +0.01%);
the hole's image 0 px
```

At 0° the shift is not zero: the camera's rays reach the off-axis dots obliquely (up to 10°).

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
3. **A residual at 50°.** At 50° the RMS error is 0.028 px at 1024 samples and 0.029 px at 256.
   4× the samples barely changes it, so it is not Monte Carlo noise. About 0.03 px at 50° is
   systematic: the estimator (its fixed ink and paper windows, on a rim stretched by the
   incidence) or the render. The model itself is calibration-rs's closed form, checked against
   Snell's law to 1e-12 (`etendue-synth` `gt` tests). It is reported, not removed: the gate holds at
   1024 samples by 0.0006 px.
4. **Small lights through a cover.** This gate lights the paper with the environment on purpose. A
   pattern under glass lit by a small emissive mesh (an annular table) gets light only along
   refracted paths, which Cycles finds by chance (no next-event estimation through a refractive
   surface). See `examples/ringgrid_cover_ur5e` and `book/src/rendering.md`.
5. **The example, end to end** (characterisation, no gate). The ground truth of
   `examples/ringgrid_cover_ur5e` has 9 captures and 700 visible ring centres. It was rendered
   with `--ambient 0`, and calibration-rs's ring-grid detector
   (`dataset_runner::detect_target`, ringgrid 0.19) was run on each view
   (`ETENDUE_RINGGRID_DATASET`, `tests/ringgrid_print.rs`):

   | Render | Markers found | RMS vs GT | Worst |
   |---|---|---|---|
   | without the cover, 64 samples | 675 / 700 | 0.115 px | 0.314 px |
   | with the cover, 64 samples | 0 / 700 | n/a | n/a |
   | with the cover, 1024 samples | 529 / 700 | 0.300 px | 2.117 px |

   Under the cover, the ring light's mirror image saturates the middle of the board, and the
   pattern is lit only through the glass. At 64 samples the pattern is noise. The covered
   ground truth calibrated with `etendue calibrate` without a cover model (calibration-rs's
   dataset has no `target_cover` yet) reprojects at 0.001 px. It still misses the truth: cx by
   0.14 px and the hand-eye by 0.18 mm and 0.016°. The pinhole and the poses absorb the cover.
