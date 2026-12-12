# G25.4: Cycles' depth of field against the production blur

- **Gate G25.4** (P25b, a rung that needs a local Blender), threshold set by the owner before
  measuring: an untilted camera's depth of field rendered by Cycles against the production blur
  of the same scene's sharp render, the detector's σ **within 3 %**.
- **Result: PASS.** The σ calibration-rs measures on the production image is 1.0051 times the one
  on Cycles' at a model σ of 1.5 px (per feature 1.0004–1.0090, SD 0.0020, 48 corners) and 1.0045
  times at 3 px (1.0036–1.0054, SD 0.0005, 48 corners): **0.51 % at worst**. The images differ by
  0.84 % and 0.77 % of the contrast at most (0.067 % and 0.074 % RMS), Cycles' sampling noise at
  1 024 samples per render pixel. The detected σ: 1.66 and 3.32 px.
- Measured 2026-12-12 on branch `p25b/image-blur` at `e6c7fb7`, Blender 5.2.2 (the pinned 5.2
  series), Cycles on the CPU, calibration-rs 1.1.0, Apple M4 Pro; four renders in 352 s.

## Procedure

```bash
cargo test --release -p etendue-cli --test g25_4_blender -- --ignored --nocapture
```

`crates/etendue-cli/tests/g25_4_blender.rs` and its Blender script `tests/g25/dof.py`:

- **The scene**: a chessboard print (6×8 inner corners, 8 mm squares) as an emissive texture
  (16-bit, 40 µm texels, each the print's mean over its area) 0.4 m in front of the camera,
  fronto-parallel; nothing is lit, so each pixel is the radiance its rays reach.
- **The camera**: a 12 mm f/2.8 thin lens (`m_p = 1`) on 5 µm pixels, 640×480, untilted, focused
  beyond the print so its defocus σ is 1.5 and 3 px (0.530 and 0.752 m from the image plane;
  0.518 and 0.740 m from the entrance pupil). A unit-focusing lens refocused changes its image
  distance and so its pinhole (fx 2456.9 and 2439.6 px): each focus has its own Blender camera
  (`lens` = fx·36 mm / width) and its own sharp render.
- **Cycles' thin lens** samples a uniform disc of diameter `lens / fstop` at the camera's origin
  and focuses on the plane `focus_distance` in front of it: the entrance pupil (`fstop` set so
  the disc is the lens's entrance pupil, 4.29 mm) focused where the lens is. Renders at 2× (1280×960),
  1 024 samples, CPU, no denoising, Cycles' default pixel filter.
- **The production path**: `BlurCamera::field` over the print's plane (Lambertian pupil
  weighting), `BlurOperator::apply_supersampled` at 2 on the sharp render, no Gaussian (Cycles has
  no diffraction); the depth-of-field render is boxed down to the camera's pixels. Both images
  then hold the same pixel filter and texture, and differ by the blur alone.
- **The comparison**: calibration-rs's chessboard detector with `measure_blur`, on 8-bit images;
  per corner (matched by board point) the ratio of `σ = √(tr Σ / 2)` on the production image to
  the one on Cycles'.

## Reading

Cycles samples the pupil uniformly; the production field weights it as a Lambertian target fills
it, which moves σ only at second order (here below 0.1 %). The 0.45–0.51 % excess is within the
noise of a 1 024-sample render and of the detector's 8-bit input (G25.2's record); the gate does
not resolve it further. The first run compared both depths of field with one sharp render (the
first focus's pinhole): 1.0051 and 0.9989, the second off by its 0.7 % smaller fx, which the
per-focus renders remove.
