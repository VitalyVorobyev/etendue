# G24.1: the light table's irradiance, rendered

- **Gate G24.1** (P24c), set before measuring: an annular light table
  (inner radius a = 125 mm, outer b = 350 mm, at z = 0, emitting +Z) over a white Lambertian
  plane facing it at h = 50, 175 and 300 mm, seen by a camera on the axis looking up. The plane's
  rendered radiance against `L_out = ρ/π · E`, `E` the closed form of
  `etendue_core::radiometry::annulus`, on the axis and at the corner of a 209.66 × 157.25 mm
  target (ρ_corner = 131 mm): **within 2 % at all six points**. On the axis the closed form is
  E/(πL) = 0.118, 0.462 and 0.429 at the three heights.
- **Result: PASS.** Worst 0.072 % (h = 175 mm, at the corner); every point within one Monte
  Carlo standard error.
- Measured: 2026-12-11, on etendue commit `6d1b4d7` (branch `p24c/light-table-render`; measured as `0686492`
  before the rebase onto `d8dcedf`, which changed no rendering code),
  calibration-rs 1.1.0, Blender 5.2.2 (Cycles, Metal, Apple M4 Pro). The first run (commit
  `73bc2b6`) had Cycles' adaptive sampling on: worst 0.105 %, with about twice the standard
  errors (note 3).

## Procedure

```bash
cargo test --release -p etendue-cli --test g24_1_light_table -- --ignored --nocapture
```

`crates/etendue-cli/tests/g24_1_light_table.rs` builds a render job by hand (job version 5):

- **The table:** an annular light of radiance L = 1 W/(m²·sr) (power π²(b² − a²) W): a
  one-sided emissive ring mesh (256 segments, radii scaled so its area is exact), strength = L,
  its back a black diffuse surface. The table is therefore an emitter with a black,
  non-reflecting surface: light the plane sends back onto it is absorbed, and the table does not
  light itself. The closed form assumes the same.
- **The plane:** a 209.66 × 157.25 mm rectangle target with the surface
  `white_reflectance = black_reflectance = 0.9`, no specular, no cover: Principled BSDF, base
  colour 0.9, specular IOR level 0, roughness irrelevant.
- **The camera:** a canonical pinhole, f = 320 px, 1024 × 1024, 20 mm below the table's centre
  looking up its axis (through the hole), on the GPU (Metal), 1024 samples per pixel, seed 0, no
  ambient light (`ambient = 0`). Photometric settings (the job has a radiance): refractive and
  reflective caustics on, `blur_glossy` 0, clamps off, 32 bounces (diffuse 8, glossy 16,
  transmission 32, transparent 8), adaptive sampling off.
- **Measurement:** every pixel whose centre's ray meets the plane within 6 mm of the probe point
  and at least 1.5 mm inside the plane's edges (the probe at the corner moves the window's mean
  inward, to ρ ≈ 126.5 mm), the mean of the three channels. The closed form is evaluated per pixel
  at the ρ where its ray meets the plane, and the two means compared. The standard error (SE) is
  that of the per-pixel residuals' mean, the Monte Carlo noise.

## Result

```text
G24.1: table r 0.125–0.35 m, L = 1 W/(m²·sr), plane ρ = 0.9, 1024 samples/px
    h mm    ρ mm    px      render      closed     error       SE  E/(πL) at the mean ρ
      50     4.0  2348    0.106345    0.106344   +0.001%   0.029%  0.1181
      50   126.6   267    0.527870    0.527960   -0.017%   0.026%  0.5866
     175     4.0   308    0.416078    0.416070   +0.002%   0.036%  0.4623
     175   126.8    39    0.497708    0.497351   +0.072%   0.094%  0.5526
     300     4.0   112    0.385586    0.385689   -0.027%   0.032%  0.4285
     300   126.4    11    0.381634    0.381551   +0.022%   0.072%  0.4239
  worst 0.072% (gate 2%): PASS
```

At the exact corner (ρ = 131.0 mm) the closed form gives E/(πL) = 0.627, 0.557 and 0.423 at the three
heights; the probe window's mean ρ is 4.5 mm inside it, and the comparison is per pixel.

## Notes

1. **The first probe was wrong, not the render.** A 5 × 5 pixel window at the corner's projection
   straddled the plane's edge at h = 300 mm (at f = 320 px a pixel there is about 1 mm) and read
   −11.9 %. The window now keeps to pixels whose rays meet the plane well inside it.
2. **Emission strength is radiance.** Blender's Emission shader of strength S on a mesh gives
   radiance S W/(m²·sr) in the EXR (as `laser_render` already relies on); the table's strength
   is `annulus_radiance(power, a, b)`. Sampling: the material's emission sampling is `FRONT`.
3. **Adaptive sampling.** Cycles samples adaptively by default: a pixel stops once its noise
   estimate is below a threshold (0.01), so `samples` is a maximum. The first run had it on
   (worst 0.105 %, standard errors 0.063–0.319 %). Photometric jobs now turn it off, and every
   pixel takes all its samples: the standard errors halve (0.026–0.094 %).
