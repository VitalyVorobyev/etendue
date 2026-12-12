# G25.1: the PSF model against a pupil ray trace

- **Gate G25.1** (P25a, `docs/pivot/PLAN.md`), thresholds set by the owner before measuring: the
  geometric defocus footprint of `CameraOptics` (`defocus_footprint`, the circle of confusion
  `coc_m` = 4σ of it) and its plane of best focus, against a brute-force ray trace through the
  pupils of an ideal thick lens with a tilted sensor, over tilts up to 15° about one axis and
  both, a ±0.35 rad field, N 2–16, pupil magnification m_p ∈ {0.5, 1, 2.3}, object distances on
  both sides of focus, and each pupil weighting (uniform, an isotropic point source, a Lambertian
  surface facing the lens and an oblique one):
  - second-moment σ (`√(tr Σ / 2)`) within **1 % RMS and 3 % max**;
  - the footprint's centroid (its offset from the chief ray) within **0.002 px**;
  - the plane of best focus within **1e-9** (m for points, rad for the normal).
- **Result: PASS** for every weighting, by nine orders of magnitude or more. What the numbers are
  exact for: an ideal lens (a collineation, unvignetted, no aberration) in geometric optics, with
  the pupil filled as named. The uniform footprint is in closed form; the weighted ones are a
  quadrature exact to rounding. σ: 8.4e-14 RMS, 2.3e-12 max (relative); centroid 2.5e-12 px;
  plane of best focus 9.0e-15. The weighted centroids are 3.7–5.6 px from the uniform ones at
  worst (on the largest blurs; at most 3.7 % of σ), and σ moves by at most 0.11 %.
- **Before P25a** the circle of confusion was the disc at the sensor's axial position under the
  image, first order in the tilt, with its centre on the chief ray. As σ = c/4 against the same
  trace: **13.7 % RMS, 47.6 % max** overall; with m_p = 1, 3.9 % RMS (5.2 % max) at ≤ 5° and
  11.9 % RMS (16.6 % max) about one axis, 13.4 % RMS (26.4 % max) about both, at 10–15°. The
  traced centroid, which it put on the chief ray, is up to 0.9 px off it at ≤ 5° and 25 px at 15°
  (both on very large blurs). Its plane of best focus (finite differences of conjugates) was
  already exact (1.6e-14 here).
- Measured 2026-12-12 on branch `p25a/optics-crate` at `d0a3867` (the pupil weighting and the
  independent bench), calibration-rs 1.1.0, Apple M4 Pro, `cargo test` (debug, 3.4 s). The first
  measurement (uniform pupil only, the bench's `v0` and sensor taken from the model) was on top of
  `3dfa196`: σ 1.7e-14 RMS, 5.7e-13 max, centroid 2.4e-12 px, focus plane 7.5e-14. The bench's
  own bisection for `v0` moves the uniform σ figures by rounding only (8.4e-14 RMS now).

## Procedure

```bash
cargo test -p etendue-optics --test g25_1_psf_model -- --nocapture
```

`crates/etendue-optics/tests/g25_1_psf_model.rs`:

- **Cameras (216):** two lenses (f = 8 mm, g = 0, focused at 0.15 m; f = 25 mm, g = 6 mm,
  focused at 0.4 m, both from the image-plane datum) × N ∈ {2, 4, 8, 16} × m_p ∈ {0.5, 1, 2.3}
  (entrance pupil at `e = f (1 − 1/m_p)` from H) × tilts (τx, τy) in degrees: (0, 0), (5, 0),
  (5, 0.29), (15, 0), (0, 15), (−15, 0), (10, −10), (15, 0.46), (15, 15). 3.45 µm pixels.
- **Points (40 per camera):** depths 0.5, 0.7, 0.85, 0.95, 1.05, 1.2, 1.5 and 2 × the focus
  distance from the entrance pupil, at field angles (0, 0), (±0.35, ±0.35), (0.35, −0.2),
  (−0.2, 0.35) rad.
- **What the trace shares with the model:** the lens's parameters (`f`, `N`, `g`, `e`), the
  focus distance, the physical tilt, the pixel pitch and principal point. Nothing derived: it
  finds the image distance `v0` by bisection on the lens equation (`1/d + 1/v = 1/f`,
  `d + v = D − g`, the root nearer the lens), and builds the sensor from the tilt with its own
  rotation (nalgebra's `Rotation3` about y by −τy after x by −τx, OpenCV's `Ry · Rx`). Both are
  checked against the model's: within 6.9e-18 (m and unit vectors). It does not use the model's
  images, exit pupil, m_p or footprint map.
- **The trace:** an ideal thick lens as its principal planes H and H′ (conjugate at unit
  magnification), its focal length (a ray at height y on H′ turns its slope by −y/f), and the
  entrance pupil (a disc of diameter f/N at `e` from H). Each point sends 1024 rays through a
  quadrature of the entrance pupil (Gauss–Legendre in r², 16 nodes, by 64 angles); their hits
  give the footprint's centroid and covariance, and the ray through the pupil's centre the chief
  ray.
- **The weights, per ray, from first principles:** each ray carries its pupil element's area
  times the flux through it, from the ray's own direction `d` (object point to pupil point) and
  length `r`: uniform, 1; a point source, the element's solid angle `|d_z| / r³`; a Lambertian
  surface element with unit normal `n_s` (toward the lens; `(0, 0, −1)` facing it, and
  `(−0.4, 0.25, −1)` normalised, oblique), that times `max(0, n_s · d / r)`. The model's weighted
  moments are a 16 × 32 Gauss–Legendre × trapezoid rule over the pupil coordinate of the
  footprint's closed-form map, with the weight written in that coordinate: a different
  discretisation and a different formula for the same physics.
- **Statistics:** relative σ errors over the 8565 points whose traced σ is at least 0.1 px;
  below it the absolute error (3.1e-13 px). "Σ shape" is ‖Σ_model − Σ_trace‖_F / tr Σ_trace.
- **The plane of best focus:** six sensor points across a 1440 × 1080 frame are traced back
  (two image-space rays through each, from two points of H′, crossed in object space); their
  distance from the model's plane, and the angle between the plane through three of them and the
  model's normal.

## Result: uniform pupil, by camera

| Cameras | σ RMS | σ max | before: σ RMS | before: σ max | Σ shape max | centroid max (px) | before: traced centroid max (px) | focus plane max | before |
|---|---|---|---|---|---|---|---|---|---|
| m_p 0.5, tilt none | 1.02e-13 | 3.66e-13 | 0.00 % | 0.00 % | 5.2e-13 | 8.4e-13 | 0.0000 | 9.0e-15 | 9.0e-15 |
| m_p 0.5, tilt ≤ 5°, one axis | 8.30e-14 | 5.01e-13 | 7.78 % | 9.83 % | 7.1e-13 | 8.7e-13 | 0.7788 | 5.8e-15 | 9.5e-15 |
| m_p 0.5, tilt ≤ 5°, both axes | 1.39e-13 | 2.25e-12 | 7.68 % | 10.06 % | 3.2e-12 | 1.2e-12 | 0.7958 | 5.9e-15 | 1.4e-14 |
| m_p 0.5, tilt 10–15°, one axis | 4.65e-14 | 2.89e-13 | 23.63 % | 31.18 % | 4.1e-13 | 2.2e-12 | 7.7482 | 8.0e-15 | 7.9e-14 |
| m_p 0.5, tilt 10–15°, both axes | 7.26e-14 | 1.40e-12 | 26.21 % | 47.55 % | 2.1e-12 | 2.4e-12 | 25.5240 | 3.7e-15 | 1.6e-14 |
| m_p 1, tilt none | 1.03e-13 | 3.07e-13 | 0.00 % | 0.00 % | 4.3e-13 | 8.2e-13 | 0.0000 | 9.0e-15 | 9.0e-15 |
| m_p 1, tilt ≤ 5°, one axis | 7.91e-14 | 3.97e-13 | 3.91 % | 5.01 % | 5.6e-13 | 7.8e-13 | 0.8213 | 5.8e-15 | 9.5e-15 |
| m_p 1, tilt ≤ 5°, both axes | 1.34e-13 | 2.11e-12 | 3.86 % | 5.15 % | 3.0e-12 | 9.5e-13 | 0.8126 | 5.9e-15 | 1.4e-14 |
| m_p 1, tilt 10–15°, one axis | 4.95e-14 | 2.82e-13 | 11.94 % | 16.59 % | 4.0e-13 | 5.7e-13 | 5.5894 | 8.0e-15 | 7.9e-14 |
| m_p 1, tilt 10–15°, both axes | 7.38e-14 | 1.34e-12 | 13.44 % | 26.36 % | 1.9e-12 | 1.2e-12 | 14.3321 | 3.7e-15 | 1.6e-14 |
| m_p 2.3, tilt none | 1.22e-13 | 4.56e-13 | 0.00 % | 0.00 % | 6.4e-13 | 1.1e-12 | 0.0000 | 9.0e-15 | 9.0e-15 |
| m_p 2.3, tilt ≤ 5°, one axis | 8.54e-14 | 4.31e-13 | 1.72 % | 2.30 % | 6.1e-13 | 6.9e-13 | 0.9404 | 5.8e-15 | 9.5e-15 |
| m_p 2.3, tilt ≤ 5°, both axes | 1.41e-13 | 2.21e-12 | 1.70 % | 2.36 % | 3.1e-12 | 1.3e-12 | 0.9275 | 5.9e-15 | 1.4e-14 |
| m_p 2.3, tilt 10–15°, one axis | 5.48e-14 | 3.28e-13 | 5.41 % | 8.30 % | 4.6e-13 | 1.8e-12 | 4.7483 | 8.0e-15 | 7.9e-14 |
| m_p 2.3, tilt 10–15°, both axes | 8.35e-14 | 1.47e-12 | 6.34 % | 13.79 % | 2.1e-12 | 2.2e-12 | 10.8707 | 3.7e-15 | 1.6e-14 |

## Result: weighted pupils, all cameras

The model against the trace with the same weights, and (last three columns) the size of the
weighting itself, trace against trace: how far the weighted centroid is from the uniform one, as
px and per uniform σ, and the relative change of σ.

| Weighting | σ RMS | σ max | σ below 0.1 px (px) | centroid max (px) | traced shift from uniform max (px) | shift / σ max | σ change max |
|---|---|---|---|---|---|---|---|
| point source | 8.36e-14 | 2.25e-12 | 3.1e-13 | 2.4e-12 | 3.676 | 2.26e-2 | 8.18e-4 |
| Lambertian, facing the lens | 8.35e-14 | 2.25e-12 | 3.1e-13 | 2.5e-12 | 4.901 | 3.01e-2 | 1.12e-3 |
| Lambertian, oblique | 8.36e-14 | 2.25e-12 | 3.1e-13 | 2.4e-12 | 5.564 | 3.68e-2 | 1.13e-3 |

## Notes

1. **Why it agrees to rounding.** An ideal lens is a collineation: the entrance pupil maps to the
   exit pupil (radius `m_p f / 2N`, upright), and every ray from a point passes its image X′. The
   footprint is the exit pupil projected from X′ onto the sensor, `B u / (1 − γ·u)` over the unit
   disc. With a uniform pupil its moments have closed forms; with a weight the model integrates
   the same map under it by a rule whose error, for the analytic integrand in the model's domain,
   is below rounding (`etendue-optics`'s `PupilWeighting` docs; a unit test checks the rule
   against one four times finer and against the closed form).
2. **What is modelled, and what is not.** Modelled: the ideal lens's geometry for any tilt and
   m_p, and how the point fills the pupil (`PupilWeighting`: uniform, the far-field limit; an
   isotropic point source, `cos θ_p / r²`; a Lambertian surface, `cos θ_s cos θ_p / r²`). Not
   modelled (and so not in this gate): aberrations, vignetting (a clipped pupil), the lens's
   transmission across the pupil, diffraction (in the budget as a fitted Gaussian,
   `σ = 0.42 λ N_w`), the pixel (`1/12` px²). The circle of confusion (`coc_m`) is the uniform
   pupil's.
3. **The size of the weighting.** It moves the centroid at first order, toward the point's side,
   by `Δ/σ ≈ 1.5 ρ_E sin θ / L` for a point source (ρ_E the entrance pupil's radius, θ the field
   angle, L the distance; `≈ 2 ρ_E sin θ / L` for a Lambertian element facing the lens), and σ at second order. At G25.1's worst point (25 mm at f/2, 0.35 rad on
   both axes, half the focus distance) the formula gives 2.1e-2 for a point source; the trace
   2.3e-2. For a small-aperture close-range camera (16 mm at f/8, 0.3 rad, 0.3 m) it is 1.5e-3.
4. **The old circle of confusion's error** grows with the tilt and with the exit cone's width
   (small m_p, small N). The P25 study measured it against the trace's mean footprint diameter
   (1–2 % RMS at 5°, 6.5 % RMS, 12–15 % max at 15°, m_p = 1); this record measures it as σ
   against the second moment, over a wider set (f/2, depths 0.5–2×, a ±0.35 rad field).
5. A compound tilt behind m_p ≠ 1 (here (5, 0.29), (10, −10), (15, 0.46), (15, 15) with
   m_p 0.5 and 2.3) has a footprint, a circle of confusion and a plane of best focus.
   `PhysicalCamera::new` still refuses it, because its projection has a skew that calibration-rs's
   intrinsics cannot hold whatever the projection frame's rotation (ADR 0012 §5).
