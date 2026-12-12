# G25.1: the PSF model against a pupil ray trace

- **Gate G25.1** (P25a, `docs/pivot/PLAN.md`), thresholds set by the owner before measuring: the
  geometric defocus footprint of `CameraOptics` (`defocus_footprint`, the circle of confusion
  `coc_m` = 4σ of it) and its plane of best focus, against a brute-force ray trace through the
  pupils of an ideal thick lens with a tilted sensor, over tilts up to 15° about one axis and
  both, a ±0.35 rad field, N 2–16, pupil magnification m_p ∈ {0.5, 1, 2.3}, and object
  distances on both sides of focus:
  - second-moment σ (`√(tr Σ / 2)`) within **1 % RMS and 3 % max**;
  - the footprint's centroid (its offset from the chief ray) within **0.002 px**;
  - the plane of best focus within **1e-9** (m for points, rad for the normal).
- **Result: PASS**, by eleven orders of magnitude: the footprint is in closed form and exact for
  an ideal lens. σ: 1.7e-14 RMS, 5.7e-13 max (relative); centroid 2.4e-12 px; plane of best
  focus 7.5e-14.
- **Before P25a** the circle of confusion was the disc at the sensor's axial position under the
  image, first order in the tilt, with its centre on the chief ray. As σ = c/4 against the same
  trace: **13.7 % RMS, 47.6 % max** overall; with m_p = 1, 3.9 % RMS (5.2 % max) at ≤ 5° and
  12–13 % RMS (17–26 % max) at 10–15°. The traced centroid, which it put on the chief ray, is up
  to 0.9 px off it at ≤ 5° and 25 px at 15° (both on very large blurs). Its plane of best focus
  (finite differences of conjugates) was already exact (1.4e-14).
- Measured 2026-12-12 on branch `p25a/optics-crate`, on top of `3dfa196` (the model; this
  record's commit adds the test), calibration-rs 1.1.0, Apple M4 Pro, `cargo test` (debug).
  Re-run after the model and the test moved into the `etendue-optics` crate (the commit after
  this record's, P25a step 4): identical figures.

## Procedure

```bash
cargo test -p etendue-optics --test g25_1_psf_model -- --nocapture
```

`crates/etendue-optics/tests/g25_1_psf_model.rs` (`etendue-core` before the crate's extraction):

- **Cameras (216):** two lenses (f = 8 mm, g = 0, focused at 0.15 m; f = 25 mm, g = 6 mm,
  focused at 0.4 m, both from the image-plane datum) × N ∈ {2, 4, 8, 16} × m_p ∈ {0.5, 1, 2.3}
  (entrance pupil at `e = f (1 − 1/m_p)` from H) × tilts (τx, τy) in degrees: (0, 0), (5, 0),
  (5, 0.29), (15, 0), (0, 15), (−15, 0), (10, −10), (15, 0.46), (15, 15). 3.45 µm pixels.
- **Points (40 per camera):** depths 0.5, 0.7, 0.85, 0.95, 1.05, 1.2, 1.5 and 2 × the focus
  distance from the entrance pupil, at field angles (0, 0), (±0.35, ±0.35), (0.35, −0.2),
  (−0.2, 0.35) rad.
- **The trace** knows the lens only as an ideal thick lens: the principal planes H and H′
  (conjugate at unit magnification), the focal length (a ray at height y on H′ turns its slope
  by −y/f), the entrance pupil (a disc of diameter f/N at `e` from H) and the sensor plane. It
  does not use the model's images, exit pupil or m_p. Each point sends 1024 rays through a
  quadrature of the uniformly filled entrance pupil (Gauss–Legendre in r², 16 nodes, by 64
  angles); their hits give the footprint's centroid and covariance, and the ray through the
  pupil's centre the chief ray.
- **Statistics:** relative σ errors over the 8565 points whose traced σ is at least 0.1 px;
  below it the absolute error (1.5e-13 px). "Σ shape" is ‖Σ_model − Σ_trace‖_F / tr Σ_trace.
- **The plane of best focus:** six sensor points across a 1440 × 1080 frame are traced back
  (two image-space rays through each, from two points of H′, crossed in object space); their
  distance from the model's plane, and the angle between the plane through three of them and the
  model's normal.

## Result

| Cameras | σ RMS | σ max | before: σ RMS | before: σ max | Σ shape max | centroid max (px) | before: traced centroid max (px) | focus plane max | before |
|---|---|---|---|---|---|---|---|---|---|
| m_p 0.5, no tilt | 1.89e-14 | 8.64e-14 | 0.00 % | 0.00 % | 1.2e-13 | 8.4e-13 | 0 | 9.0e-15 | 9.0e-15 |
| m_p 0.5, ≤ 5°, one axis | 2.24e-14 | 1.90e-13 | 7.78 % | 9.83 % | 3.4e-13 | 8.7e-13 | 0.78 | 5.8e-15 | 9.5e-15 |
| m_p 0.5, ≤ 5°, both axes | 1.70e-14 | 2.29e-13 | 7.68 % | 10.06 % | 3.3e-13 | 1.2e-12 | 0.80 | 7.1e-15 | 1.4e-14 |
| m_p 0.5, 10–15°, one axis | 4.72e-15 | 2.89e-14 | 23.63 % | 31.18 % | 4.4e-14 | 2.2e-12 | 7.75 | 7.5e-14 | 1.2e-14 |
| m_p 0.5, 10–15°, both axes | 2.15e-14 | 4.71e-13 | 26.21 % | 47.55 % | 6.9e-13 | 2.4e-12 | 25.52 | 1.1e-14 | 7.0e-15 |
| m_p 1, no tilt | 1.59e-14 | 7.24e-14 | 0.00 % | 0.00 % | 1.0e-13 | 8.2e-13 | 0 | 9.0e-15 | 9.0e-15 |
| m_p 1, ≤ 5°, one axis | 2.24e-14 | 2.22e-13 | 3.91 % | 5.01 % | 3.3e-13 | 7.8e-13 | 0.82 | 5.8e-15 | 9.5e-15 |
| m_p 1, ≤ 5°, both axes | 1.34e-14 | 9.40e-14 | 3.86 % | 5.15 % | 1.4e-13 | 9.5e-13 | 0.81 | 7.1e-15 | 1.4e-14 |
| m_p 1, 10–15°, one axis | 5.35e-15 | 3.50e-14 | 11.94 % | 16.59 % | 5.0e-14 | 5.7e-13 | 5.59 | 7.5e-14 | 1.2e-14 |
| m_p 1, 10–15°, both axes | 1.14e-14 | 1.66e-13 | 13.44 % | 26.36 % | 2.4e-13 | 1.2e-12 | 14.33 | 1.1e-14 | 7.0e-15 |
| m_p 2.3, no tilt | 2.57e-14 | 1.29e-13 | 0.00 % | 0.00 % | 1.8e-13 | 1.1e-12 | 0 | 9.0e-15 | 9.0e-15 |
| m_p 2.3, ≤ 5°, one axis | 2.35e-14 | 1.74e-13 | 1.72 % | 2.30 % | 2.5e-13 | 6.9e-13 | 0.94 | 5.8e-15 | 9.5e-15 |
| m_p 2.3, ≤ 5°, both axes | 1.47e-14 | 7.23e-14 | 1.70 % | 2.36 % | 1.2e-13 | 1.3e-12 | 0.93 | 7.1e-15 | 1.4e-14 |
| m_p 2.3, 10–15°, one axis | 8.15e-15 | 6.13e-14 | 5.41 % | 8.30 % | 8.7e-14 | 1.8e-12 | 4.75 | 7.5e-14 | 1.2e-14 |
| m_p 2.3, 10–15°, both axes | 2.68e-14 | 5.72e-13 | 6.34 % | 13.79 % | 8.1e-13 | 2.2e-12 | 10.87 | 1.1e-14 | 7.0e-15 |
| **all** | **1.70e-14** | **5.72e-13** | **13.70 %** | **47.55 %** | 8.1e-13 | **2.4e-12** | 25.52 | **7.5e-14** | 1.4e-14 |

## Notes

1. **Why exact.** An ideal lens is a collineation: a uniformly filled entrance pupil maps to a
   uniformly filled exit pupil (radius `m_p f / 2N`), and every ray from a point passes its image
   X′. The footprint is that disc projected from X′ onto the sensor, `B u / (1 − γ·u)` with `u`
   uniform on the unit disc, whose first and second moments have closed forms
   (`optics::psf`'s docs). The agreement is the trace's rounding.
2. **What is not modelled** (and so not in this gate): aberrations, vignetting (a clipped pupil),
   a non-uniform pupil (the `cos⁴`-type fall-off across a wide pupil), diffraction (in the
   budget as a Gaussian, `σ = 0.42 λ N_w`), the pixel (`1/12` px²).
3. **The old circle of confusion's error** grows with the tilt and with the exit cone's width
   (small m_p, small N). The P25 study measured it against the trace's mean footprint diameter
   (1–2 % RMS at 5°, 6.5 % RMS, 12–15 % max at 15°, m_p = 1); this record measures it as σ
   against the second moment, over a wider set (f/2, depths 0.5–2×, a ±0.35 rad field).
4. A compound tilt behind m_p ≠ 1 (here (5, 0.29), (10, −10), (15, 0.46), (15, 15) with
   m_p 0.5 and 2.3) has a footprint, a circle of confusion and a plane of best focus.
   `PhysicalCamera::new` still refuses it, because its projection has a skew that calibration-rs's
   intrinsics cannot hold whatever the projection frame's rotation (ADR 0012).
