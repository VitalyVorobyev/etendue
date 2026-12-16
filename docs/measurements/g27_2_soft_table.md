# G27.2: a soft-edged light table's irradiance, rendered

- **Gate G27.2** (P27 step 3), G24.1's set-up and tolerance with the station's table: an annular
  light table (inner radius a = 90 mm, outer b = 350 mm, at z = 0, emitting +Z) whose radiance
  rises over 100 mm from each edge as a raised cosine (`LightShape::Annulus::edge_taper`,
  calib-light's `edge_taper_m`), over a white Lambertian plane facing it at h = 50, 175 and
  300 mm, seen by a camera on the axis looking up. The plane's rendered radiance against
  `L_out = ρ/π · E`, `E` from `etendue_core::radiometry::annulus_taper::tapered_annulus_irradiance`,
  on the axis and at the corner of a 209.66 × 157.25 mm target: **within 2 % at all six points**.
- **Result: PASS.** Worst 0.047 %; every point within one Monte Carlo standard error.
- Measured: 2026-12-16, on etendue commit `8ece8f7` (branch `station/soft-annulus`),
  calibration-rs 1.4.0, Blender 5.2.2 (Cycles, Metal, Apple M4 Pro).

## What is compared

- **The analytic side.** The radiance is `L·t(r)`; between the ramps `t = 1`, in a ramp of width
  `w` it is `(1 − cos(π d / w)) / 2` at the distance `d` from the edge. The table is a stack of
  thin uniform rings, each a difference of two discs, so by parts its irradiance is the disc's
  closed form (`disc_irradiance`, G24.1's) averaged over the outer ramp less the same over the
  inner one, with the ramp's slope as the weight: a one-dimensional Gauss–Legendre quadrature
  (16 panels of 8 nodes per ramp). With both widths zero it is G24.1's closed form bit for bit
  (unit test). The unit tests check it against a two-dimensional quadrature of
  `L ∫ t cos θ cos θ′ / d² dA` to 1e-5, and the effective area
  `π(b² − a²) − π w_in (a + w_in k) − π w_out (b − w_out k)`, `k = 1/2 − 2/π²`, against the
  profile's integral to 1e-9. calib-light's export of this table (9.870894 W/(m²·sr), 6.858496 W
  emitted, by its own 1 mm midpoint rule) is reproduced to 1e-5.
- **The rendered side.** The emitter is G24.1's one-sided ring mesh; its emission strength is
  `L·t(r)` built from shader nodes on the point's radius in the ring's own frame
  (`etendue_blender/emitters.py`, the same expression as `shapes.edge_taper`, unit-tested).
  `power_w` is the total emitted power, so the job's radiance is that of the untapered part,
  `P / (π · A_eff)`.
- The plane, the camera, the samples (1024 per pixel, seed 0, GPU) and the measurement window
  are G24.1's ([record](g24_1_annulus_irradiance.md)).

## Procedure

```bash
cargo test --release -p etendue-cli --test g27_2_soft_table -- --ignored --nocapture
```

## Result

```text
G27.2: table r 0.09–0.35 m, ramps 0.1 and 0.1 m, L = 1 W/(m²·sr), plane ρ = 0.9, 1024 samples/px
    h mm    ρ mm    px      render    analytic     error       SE    E/(πL)  hard edges
      50     4.0  2348    0.083157    0.083154   +0.004%   0.026%    0.0924  0.2164
      50   126.6   267    0.395134    0.395157   -0.006%   0.030%    0.4390  0.8523
     175     4.0   308    0.321308    0.321363   -0.017%   0.050%    0.3571  0.5909
     175   126.8    39    0.385479    0.385298   +0.047%   0.111%    0.4281  0.6505
     300     4.0   112    0.286970    0.286944   +0.009%   0.048%    0.3188  0.4939
     300   126.4    11    0.280169    0.280300   -0.047%   0.238%    0.3114  0.4770
  worst 0.047% (gate 2%): PASS
```

The last column is the hard-edged ring of the same radii and the same radiance: at equal
radiance the ramps take 40 to 57 % of the irradiance here, which is why a hard-edged annulus of
the same flux is not a stand-in for the soft table.
