# G28.2 — a rendered matte cell against its radiosity (P28 step 2)

- **Gate** (PLAN.md, as stated): a rendered cell against a radiosity solve: the walls' radiance
  and the target's irradiance within **3 %** at a wall reflectance of 0.56, 0.90 and 0.95.
- **Result: PASS.** Worst gated error 1.70 % (the ceiling at ρ = 0.56, where it is the
  reference's patch size: note 2). At ρ = 0.95 the six walls agree within 0.07 %.
- **Measured:** 2026-12-18 on the work tree of branch `p28/enclosure`, base commit `a14f87e`
  plus the change that adds this record (the enclosure, its render path, the radiosity, the
  test). Blender 5.2.2 LTS (pinned series 5.2), GPU (Metal), 1024 samples per pixel, seed 0.
- **Command:** `cargo test --release -p etendue-cli --test g28_2_enclosure -- --ignored --nocapture`
  (`crates/etendue-cli/tests/g28_2_enclosure.rs`); 2 min 13 s.

## Set-up

A `SceneSpec` with one enclosure, closed, 1 × 1 × 1 m, every face of reflectance ρ, and four
cove strips: `area` lights of 10 × 800 mm, 30 mm from each wall and 100 mm under the ceiling,
facing up, 6π W together (the cavity's mean wall radiance is then ρ/(1 − ρ)). The job takes its
walls and its bounce limit from the scene (`job_enclosures`, `scene_diffuse_bounces`), the
reference its box and strips (`etendue_synth::cell::solve_cell`, 16 patches along each axis:
1536 patches).

| Probe | What is compared |
|---|---|
| the six faces | From the centre of the cell a camera looks at the centre of a face; every pixel whose ray meets the wall within 120 mm of that centre (4628 pixels) against the radiance of the **patch** the same ray meets in the solve (`Radiosity::seen`). Also, reported: against the solve's **final gather** at the pixel's wall point (`gathered_radiance`). |
| `over strip` (reported) | The same on the `x_max` wall 10 to 90 mm above a strip, where the wall's radiance changes fivefold within one patch. |
| `level`, `upright` | A 40 mm Lambertian card (ρ = 0.9), level and facing up at (0.25, 0.2, 0.3) m, or upright and facing +x at (−0.3, −0.25, 0.6) m, seen square on from 0.3 m: `π L / ρ` of the pixels within 15 mm of its centre against the solve's **irradiance** at five points of it (`Radiosity::irradiance`, direct and from the walls). |

`SE` is the standard error of the mean of the pixels' residuals (Monte Carlo noise, and for the
walls the patches' steps): at most 0.13 % on a gated row, against a gate of 3 %. `8³ − 16³` is
what the reference changes by on half the patches.

## Result

```
G28.2: a closed 1 m cell, four cove strips (18.850 W), 1024 samples/px, reference on 16³ patches
ρ = 0.56: 15 diffuse bounces (residual 9.4e-5), rendered in 10 s; solve: 36 sweeps, bound 9.8e-11, direct light +1.11e-4 of the power, mean wall radiance 1.27287 (cavity 1.27273)
  probe          px     render  reference     error       SE  8³ − 16³   gathered     error
  x_min        4628    0.62834    0.63121   -0.454%   0.124%   +1.037%     0.63099   -0.420%
  x_max        4628    0.62821    0.63121   -0.475%   0.122%   +1.037%     0.63099   -0.440%
  y_min        4628    0.62698    0.63121   -0.670%   0.127%   +1.037%     0.63099   -0.635%
  y_max        4628    0.62930    0.63121   -0.303%   0.122%   +1.037%     0.63099   -0.268%
  floor        4628    0.69918    0.70017   -0.140%   0.116%   +0.286%     0.70078   -0.228%
  ceiling      4628    0.61866    0.62936   -1.700%   0.112%   +1.552%     0.62555   -1.100%
  over strip    212    5.80090    4.53412  +27.939%   2.268%   -2.105%     5.78870   +0.211%  (reported)
  level        5024    4.92953    4.94659   -0.345%   0.085%   +0.475%
  upright      5024    3.68180    3.69984   -0.488%   0.097%   +0.687%
ρ = 0.9: 87 diffuse bounces (residual 9.4e-5), rendered in 27 s; solve: 212 sweeps, bound 9.0e-11, direct light +1.11e-4 of the power, mean wall radiance 9.00100 (cavity 9.00000)
  probe          px     render  reference     error       SE  8³ − 16³   gathered     error
  x_min        4628    7.84858    7.85721   -0.110%   0.070%   +0.284%     7.85661   -0.102%
  x_max        4628    7.84839    7.85721   -0.112%   0.070%   +0.284%     7.85661   -0.105%
  y_min        4628    7.84844    7.85721   -0.112%   0.069%   +0.284%     7.85661   -0.104%
  y_max        4628    7.84850    7.85721   -0.111%   0.070%   +0.284%     7.85661   -0.103%
  floor        4628    8.03808    8.04128   -0.040%   0.067%   +0.090%     8.04344   -0.067%
  ceiling      4628    7.65277    7.67896   -0.341%   0.070%   +0.452%     7.67113   -0.239%
  over strip    212   17.32116   15.31320  +13.113%   1.108%   -2.325%    17.28889   +0.187%  (reported)
  level        5024   30.14374   30.19353   -0.165%   0.062%   +0.136%
  upright      5024   27.78660   27.81892   -0.116%   0.065%   +0.211%
ρ = 0.95: 179 diffuse bounces (residual 9.8e-5), rendered in 50 s; solve: 440 sweeps, bound 1.0e-10, direct light +1.11e-4 of the power, mean wall radiance 19.00211 (cavity 19.00000)
  probe          px     render  reference     error       SE  8³ − 16³   gathered     error
  x_min        4628   17.76993   17.77404   -0.023%   0.055%   +0.148%    17.77336   -0.019%
  x_max        4628   17.76689   17.77404   -0.040%   0.056%   +0.148%    17.77336   -0.036%
  y_min        4628   17.77370   17.77404   -0.002%   0.054%   +0.148%    17.77336   +0.002%
  y_max        4628   17.78153   17.77404   +0.042%   0.055%   +0.148%    17.77336   +0.046%
  floor        4628   17.98046   17.98148   -0.006%   0.054%   +0.048%    17.98401   -0.020%
  ceiling      4628   17.54350   17.55569   -0.069%   0.056%   +0.236%    17.54707   -0.020%
  over strip    212   27.97873   25.86177   +8.186%   0.693%   -1.601%    27.93967   +0.140%  (reported)
  level        5024   61.72361   61.80841   -0.137%   0.052%   +0.070%
  upright      5024   59.17677   59.22001   -0.073%   0.053%   +0.112%
bounce limit at ρ = 0.95 (the x_max wall; the job asks for 179):
  bounces     render  reference      ratio       SE  1 − ρ^(N+1)
        4    3.06642   17.77404     0.1725   0.017%       0.2262
        8    5.78941   17.77404     0.3257   0.024%       0.3698
       16    9.81532   17.77404     0.5522   0.033%       0.5819
       32   14.26728   17.77404     0.8027   0.042%       0.8160
       64   17.08766   17.77404     0.9614   0.051%       0.9644
      128   17.74251   17.77404     0.9982   0.055%       0.9987
      179   17.76689   17.77404     0.9996   0.056%       0.9999
  worst gated error 1.700% (gate 3%): PASS
```

## The bounce limit

In a closed cell a path cut after `N` diffuse bounces loses about `ρ^(N+1)` of the walls'
light. The last table is the render of the `x_max` wall at ρ = 0.95 with the limit forced: the
8 bounces of a photometric render without an enclosure give **33 %** of the light, 32 give
80 %, 128 give 99.8 %, and the 179 the job asks for (`ρ^(N+1) ≤ 1e-4`) agree with the solve to
0.04 % (SE 0.06 %). The wall's centre is a little under `1 − ρ^(N+1)` at a low limit because
the first bounces light the ceiling and the upper walls, not the middle of a wall.

- What Cycles does (Blender 5.2.2, read from the run, not assumed): `diffuse_bounces` and
  `max_bounces` end a path; the job's `render.diffuse_bounces` sets the first and the script
  sets `max_bounces` 32 above it (both capped at Cycles' 1024, which is reached at ρ ≈ 0.991:
  above it a render reads low, by `ρ^1025`). Before the limit Cycles ends paths by Russian
  roulette (`min_light_bounces` = 0, its default). That is unbiased: with `min_light_bounces`
  raised the mean of a test render did not move beyond its noise (19.040 against 19.057 with 128
  at a limit of 128, 19.064 against 19.090 with 64 at a limit of 1024, SE 0.013 to 0.018; a
  scratch render of a cell of the same kind, not part of the test), and it is why 179 bounces cost 50 s where 15 cost 10 s.
- A scene without an enclosure renders as before: its job has no `enclosures`, no
  `diffuse_bounces` and no mesh `reflectance`
  (`a_scene_without_an_enclosure_renders_the_job_it_did_before`, `crates/etendue-synth/tests/cell.rs`),
  and G24.1, G27.2 and G28.1 re-run to the digits of their records.

## Notes

1. **`area` lights emit radiant watts.** A Blender area lamp of `energy = P` puts on a
   Lambertian plane what a one-sided Lambertian rectangle emitting `P` radiant watts does
   (a scratch render of a 500 × 10 mm lamp 1 m over a white plane: 0.996 of the closed form at 64
   samples, the offset being the probe's width); the script needs no correction. The gate
   confirms it with the strips' geometry: the walls right over a strip, in the direct light,
   agree with the final gather to 0.14 to 0.21 %, and a strip that emitted from both sides, or
   not as a Lambertian, would show on the floor and on the ceiling. A camera does not see an
   area lamp (Blender's default ray visibility); glossy rays do, so a cover mirrors it.
2. **The errors at ρ = 0.56 are the reference's.** There the first bounce is 44 % of the wall's
   light, and it is uneven on the scale of a patch (62 mm): the reference moves by 1.0 to 1.6 %
   between 8³ and 16³ patches, and the render lies beyond the finer one by less than that step on
   the walls (0.3 to 0.7 %) and by about as much again on the ceiling (1.7 %).
   At ρ = 0.95 the light is nearly all inter-reflection, which is smooth, and reference and
   render agree within the noise. The patch radiance is a mean: on the wall over a strip it is
   8 to 28 % under the render, where the final gather of the same solve (exact direct light at
   the point, the other walls' patches gathered) is within 0.21 %. The study should read walls
   near strips through `gathered_radiance`, or `irradiance`, not through the patches.
3. **Anything in a bright cell takes light, and the solve does not know it.** The walls of a
   ρ = 0.95 cell absorb like `(1 − ρ)·A = 0.3 m²` of black. In a first run both cards stood in
   the cell in every shot: 4 faces × 16 cm² × (1 − 0.9) = 6.4 cm² of black, 0.21 % of that, and
   every wall read 0.16 to 0.28 % low at ρ = 0.95 (0.1 % lower than now at 0.9, the same at 0.56). With each
   card in the cell only for its own shot the walls agree (the table above), and a card reads
   0.07 to 0.14 % low at ρ = 0.95: its own shade. A robot and a sensor housing are hundreds of times that
   area: step 3's irradiance with the robot inside must come from renders, with the robot's and
   the housing's reflectances stated (`reflectance` on a robot and a part), and the radiosity is
   the empty cell's upper bound.
4. **The solve.** Jacobi sweeps, stopped at the bound `ρ/(1 − ρ)·‖ΔB‖∞ ≤ 1e-10·‖B‖∞`: 36, 212
   and 440 sweeps. The patches receive the strips' power to +1.1e-4 (the one quadrature: the
   direct light averaged over a patch), and the solved mean wall radiance is the cavity's
   `Φρ/(πA(1 − ρ))` to the same 1.1e-4. View factors are closed forms: rows sum to 1 within
   1e-12, reciprocity holds to 1e-15 (unit tests).
5. **What this does not show:** an enclosure with open faces or faces of different reflectance
   in a render (the solve's own tests cover them; the script builds only the faces that are
   not open), a cover's veil in a cell (step 3), and occlusion of the ground truth by a wall:
   the analytic visibility test does not take walls as occluders (cameras are inside the cell).
