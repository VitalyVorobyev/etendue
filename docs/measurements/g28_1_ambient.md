# G28.1 — the scene's ambient light, rendered (P28 step 1)

- **Gate** (proposed by the architect, as stated): (a) a Lambertian target of reflectance ρ under
  ambient only renders at radiance ρ·L within **2 %**; (b) under a clear cover (n = 1.52) viewed
  near normal incidence the veil added to a black patch matches Fresnel's R·L within **2 %**.
- **Result: PASS.** Worst error of the gated rows 0.023 %.
- **Measured:** 2026-12-18 on the work tree of branch `p28/scene-ambient`, base commit `349a04f`
  plus the change that adds this record (the test, `RenderSettings::lit_by`, the job's
  `ambient_color`, the script's coloured world). Blender 5.2.2 LTS (pinned series 5.2), GPU
  (Metal), 512 samples per pixel, seed 0.
- **Command:** `cargo test --release -p etendue-cli --test g28_1_ambient -- --ignored --nocapture`
  (`crates/etendue-cli/tests/g28_1_ambient.rs`).

## Set-up

A scene with `ambient = {radiance: 0.5, color: [1.0, 0.5, 0.25]}`, no lights, validated, and
`RenderSettings { photometric: true, .. }.lit_by(&scene, None)` — so the world is the scene's
ambient through the one precedence function, and its colour travels to Blender. A camera 0.6 m
above three 0.2 m patches in the `z = 0` plane (x = −0.25, 0, +0.25 m), looking down. The
pixels averaged are those whose ray meets a patch within 60 mm of its centre and 4 mm inside its
edges (about 15 400 per patch); each colour channel is compared on its own.

| Patch | Surface | Expected per channel |
|---|---|---|
| `lambert` | bare, ρ = 0.5 | `ρ · c · L` |
| `veil` | ρ = 0 under a clear 1.6 mm cover, n = 1.52 | `R(θ) · c · L`, `R` Fresnel's at the pixel's incidence (0.0426 at the axis) |
| `covered` | ρ = 0.2 under the same cover (reported, not gated) | `(ρ · f(ρ, θ) + R(θ)) · c · L`, `f` Saunderson's `PrintTransfer` |

## Result

```
G28.1: ambient L = 0.5 W/(m²·sr), colour [1.0, 0.5, 0.25], 512 samples/px
  patch     ch    px     render   expected     error       SE
  lambert    R 15406   0.249997   0.250000   -0.001%   0.000%
  lambert    G 15406   0.124999   0.125000   -0.001%   0.000%
  lambert    B 15406   0.062499   0.062500   -0.001%   0.000%
  veil       R 15380   0.021295   0.021290   +0.023%   0.015%
  veil       G 15380   0.010648   0.010645   +0.023%   0.015%
  veil       B 15380   0.005324   0.005323   +0.023%   0.015%
  covered    R 15406   0.064343   0.064231   +0.175%   0.033%  (reported)
  covered    G 15406   0.032172   0.032116   +0.175%   0.033%  (reported)
  covered    B 15406   0.016086   0.016058   +0.175%   0.033%  (reported)
  worst 0.023% (gate 2%): PASS
```

## Notes

1. **How the veil is separated, and its expected value.** The patch's pattern has reflectance 0
   and the cover is a glass slab open below (`render.py`'s `cover`): the pattern closes it in
   optical contact, so there is one air–glass interface, the top face, and what crosses it is
   absorbed. The radiance of the patch is then the ambient light mirrored once, `R(θ)·L`, with
   nothing to subtract and no inter-reflection to derive away (the same construction as G24.3
   (ii)). The expected value is the single face's, as the brief states; it is not tuned.
2. **The covered, lit patch** (reported) agrees to +0.18 %: Saunderson's correction as
   `radiometry::mirror` applies it to the ambient light (`ρ·L` through the cover's transfer plus
   the top face's `R·L`) is what Cycles renders, which supports step 3's glare numbers.
3. **Colour** reaches the render: the three channels scale as 1 : 0.5 : 0.25 to the digit.
4. **What this does not show:** that the criterion's `ambient_radiance` is right for a coloured
   ambient (it takes the Rec. 709 luminance of `radiance × color`), or an enclosure's inter-
   reflections (G28.2).
