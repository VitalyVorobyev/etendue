# A laser line under a clear cover: scatter on the ink layer

A study of real laser frames of an e-paper reader (cover about 1.55 mm, index about 1.5, clear)
found that the line does not scatter on the cover's top face, as
[laser_under_cover.md](laser_under_cover.md) had it. The sheet refracts into the cover, scatters
on the ink layer and is seen back through the cover. etendue now models that for a clear cover
(`laser_scatter = pattern`, the default of a `clear` finish) and keeps the top-face model for an
anti-glare one (`cover_top`).

This record measures the new model against Snell's law derived apart from it, the cost of each
wrong assumption on synthetic data, and the same cost at a real rig's poses against the real
study's aggregates. Characterisation: no gate of its own. G5.3's limits are reported where
`etendue calibrate` runs: they failed there on calibration-rs 1.4.0, as they must, and pass on
1.5.0, which reads the line on the pattern (the dated section below).

## When and where

- Measured 2026-12-16 on an Apple M4 Pro, rustc 1.95.0, calibration-rs 1.4.0.
- etendue branch `laser/ink-layer-scatter`, commit `4dba59e`.
- CI runs all but the last:

```bash
cargo test -p etendue-core laser::cover                                   # the refraction
cargo test -p etendue-synth --all-features laser_cover laser_render       # stripe, ground truth, compositor
cargo test -p etendue-cli --test laser_scatter -- --nocapture             # the plane study, calibrate
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json && cargo run -p etendue-wasm --example g01_verify -- target/g01.json
ETENDUE_LASER_SCATTER_DATASET=<dataset> cargo test -p etendue-cli --test laser_scatter -- --ignored --nocapture
```

## The model

Target frame: the pattern on `z = 0`, the cover up to `z = t`, index `n`. A ray from the laser's
apex `A` enters the top face at `E`, refracts (`sin θ = n sin θ′`) and reaches the pattern at
`P = E + t·tan θ′_l·ĥ` (closed form: `etendue_core::laser::cover::refract_to_pattern`). A camera
at `C` sees `P` where its refracted ray leaves the top face, `X` (calibration-rs's
`TargetCover::exit_point`, the one the pattern's features use). The laser's plane holds `A` and
`E`, not `P` and not `X`:

```text
X − E = t (tan θ′_c ĥ_c − tan θ′_l ĥ_l)
```

with `ĥ_c`, `ĥ_l` the horizontal directions from `P` toward the camera and the laser. The ground
truth (`etendue-synth::laser_cover`, `dataset::emit`), the laser compositor and the studio's
overlay (`@etendue/wasm` `laserStripe`) all go through those two functions.

## Closed form (CI)

Derived in the tests from Snell's law in angles (`asin`, `tan`) and bisection, with no code
shared with the model's vector forms.

| Check | Where | Result |
|---|---|---|
| lateral run of a refracted ray, `t·tan(asin(sin θ / n))`, θ = 0–70°, three azimuths | `etendue-core` `laser::cover` | within 1e-15 m |
| the entry point of the pattern point a ray lights is where the ray entered | the same | within 1e-15 m |
| the stripe's mid-fan point: top-face stripe `t·tan θ` short of the bare stripe, the pattern's `t·tan θ′` past it; `t` = 0.5, 1.55, 3 mm, θ = 0–60° | `etendue-synth` `laser_cover` | within 1e-12 m |
| the line on the pattern is not a plane's cut: mid-fan against 22° along the fan | the same | 1 to 100 µm apart |
| what a camera images of a pattern point, against Snell by bisection | the same | within 1e-12 m |
| ground truth: stripe points on `z = 0`; each one's entry point on the laser's true plane (camera frame) | `etendue-synth` `tests/laser_cover.rs` | within 1e-12 m |
| ground truth: pixel against the projection of the exit point | the same | within 1e-9 px |
| every stripe pixel: `X − E` against the formula above, in angles | `etendue-cli` `tests/laser_scatter.rs` | within 1e-12 m |

The stripe's offset on the pattern from where the sheet enters the cover, `t·tan θ′` at
`n = 1.5` (µm), and beside it where an unrefracted sheet would land under a 1.55 mm cover:

| incidence | `t` = 0.5 mm | 1.55 mm | 3 mm | unrefracted, 1.55 mm |
|---|---|---|---|---|
| 10° | 58 | 181 | 350 | 273 |
| 20° | 117 | 363 | 703 | 564 |
| 30° | 177 | 548 | 1061 | 895 |
| 45° | 267 | 829 | 1604 | 1550 |
| 60° | 354 | 1096 | 2121 | 2685 |

## wasm = native (G0.1)

The probe gained the three-camera laser rig over the clear cover (its noisy observations, the
stripes scattered on the pattern): 305 912 values, 0 bit mismatches, PASS. G2.1: 978 359 bytes
gzipped (limit 1 572 864).

## What a wrong assumption costs a laser plane

Truth: the line on the pattern, 1.55 mm clear cover, exact stripe pixels. With the **true**
cameras and target poses, each pixel is placed as an assumption has it and a plane is fitted:

- `cover_top`: the pixel's ray met with the top face, which is what calibration-rs 1.4.0 does
  with a laser pixel over a cover (`optim::factors::laserline::laser_surface_pose`: the target
  pose moved by the thickness toward the camera, the ray not refracted);
- no cover: the ray met with the pattern's plane;
- `pattern`: the ray refracted to the pattern, then the laser's entry point for that point.

The offset is the fitted plane's distance from the true one at the stripes, along the normal
away from the camera: negative, the plane is short of the light; positive, beyond it.

| Cell | Assumed | Plane offset at the stripes | Tilt |
|---|---|---|---|
| `rig3_laser_ur5e` (three cameras, a laser each), index 1.5 | `pattern` | under 0.001 µm | under 1e-6° |
| | `cover_top` | −98.0 to −98.4 µm | 0.011° |
| | no cover | +60.4 to +60.5 µm | 0.007–0.008° |
| a head from `laser_ur5e` (one camera, its laser), index 1.5 | `pattern` | under 0.001 µm | under 1e-6° |
| | `cover_top` | −73.8 µm | 0.007° |
| | no cover | +45.1 µm | 0.014° |
| a six-camera rig with a laser per camera at a real run's 20 poses (a private cell; medians of six, their spread under 5 µm), index 1.52 | `pattern` | under 0.001 µm | under 1e-6° |
| | `cover_top` | **−218 µm** | **0.085°** |
| | no cover | **+160 µm** | 0.075° |

The real study's aggregates on that rig's own laser frames: about **−235 µm and 0.087°** for the
top-face assumption and about **+163 µm** for no cover. The simulation at the real poses has
both signs and is within 8 % and 2 % of the sizes. The two example cells have the signs and
smaller sizes: their cameras look at the target less obliquely.

### Through `etendue calibrate` (calibration-rs 1.4.0)

calibration-rs 1.4.0 has one laser scatter, `cover_top`, so `--cover-model auto` (and `stated`,
`estimate`) reads the line on the top face. The plane is compared in its own camera's frame.

| Cell | `--cover-model` | Plane offset at the stripes | Tilt | G5.3 |
|---|---|---|---|---|
| `rig3_laser_ur5e` | auto (cover stated, `cover_top`) | −98.3 to −98.5 µm | 0.011° | FAIL: laser normal 0.011°, distance 0.19 mm; points triangulated 1.0 mm rms off |
| | `none` | −149 to −160 µm | 0.018–0.020° | FAIL |
| the head | auto | −81.0 µm | 0.003° | — |
| | `none` | +30.6 µm | 0.002° | — |

- With the cover stated, the cameras, rig and hand-eye close on the corners (hand-eye 9e-6° and
  2e-5 mm), so the rig's planes are the top-face fit of the table above, within 0.3 µm. This is the
  bias a `pattern` dataset has in etendue today.
- `none` leaves the cover out of the corners too. On the rig the target then comes out raised,
  and the planes with it: the offset is negative, unlike the no-cover row with true poses. A
  single camera's own poses absorb most of that.
- The rig's triangulation angle is small here, so a 0.1 mm plane offset is 1 mm along the ray.
- `etendue calibrate` prints a note on such a dataset. It does not correct the pixels.

The triangulation row (G5.3c) compares with the stripe's own point where the camera sees it
directly. For a line under a cover its truth is now the same pixel triangulated with the true
camera, plane and pose: a head does not model the glass, and the row is about the calibration.

### 2026-12-17: through `etendue calibrate` on calibration-rs 1.5.0

calibration-rs 1.5.0 reads a laser line on the pattern under a cover (`laser_scatter = pattern`),
given each laser's apex in its camera's frame. `etendue calibrate` now passes the dataset's
scatter and, for `pattern`, the ground truth's `camera_apexes` (the laser's origin in each
camera's projection frame, the frame of its `camera_planes`; each apex lies on its plane within
1e-12 m). The single-camera hand-eye stage of a head takes the stated cover too. The 1.4.0 table
above stays as measured.

- Measured 2026-12-17 on an Apple M4 Pro, rustc 1.95.0, calibration-rs 1.5.0.
- etendue branch `deps/calibration-rs-1.5.0` (the bump at `6c562d7`, then the wiring), on `main`
  at `9410983`. `cargo test -p etendue-cli --test laser_scatter -- --nocapture` (CI).

| Cell | `--cover-model` | Plane offset at the stripes | Tilt | G5.3 |
|---|---|---|---|---|
| `rig3_laser_ur5e` | auto (cover stated, `pattern`) | −0.001 to −0.002 µm | under 5e-6° | **PASS**: laser normal ≤ 4.1e-6° (limit 0.01°), distance ≤ 3.8e-5 mm (limit 0.05 mm); triangulated max ≤ 8.0e-5 mm (G5.3c, limit 0.05 mm); hand-eye 2.4e-7°, 2.5e-7 mm |
| | `none` | −149 to −160 µm | 0.018–0.020° | FAIL (as on 1.4.0: the cover left out) |
| the head | auto | −0.015 µm | 1e-6° | **PASS**: laser normal 1.5e-6°, distance 2.0e-7 mm, hand-eye 1.4e-6° and 1.4e-6 mm, triangulated max 6.8e-7 mm |
| | `none` | +30.6 µm | 0.002° | FAIL (cx, hand-eye translation 0.27 mm, triangulated 0.60 mm) |

On 1.4.0 the rig failed G5.3 by the top-face bias (normal 0.011°, distance 0.19 mm, points
1.0 mm rms off) and the head's hand-eye did not close at all (no cover in its hand-eye stage).
The note `etendue calibrate` printed on such a dataset is now printed under `--cover-model none`
only.

**The private six-camera cell** (`station_rig6_real_poses_ink_layer`: 1.55 mm cover of index
1.52, a laser per camera, the real run's 20 poses; aggregates of six cameras), the same dataset
calibrated by the 1.4.0 and the 1.5.0 build:

| Observations | calibration-rs | Laser normal error | Laser distance error | Points triangulated, max |
|---|---|---|---|---|
| the truth's own pixels (exact) | 1.4.0 (`cover_top`) | 0.084–0.085° | 0.446–0.449 mm | 1.11–1.12 mm (G5.3 FAIL) |
| | 1.5.0 (`pattern`) | ≤ 9.1e-7° | ≤ 2.6e-6 mm | ≤ 4.6e-6 mm (G5.3 PASS) |
| `etendue detect`'s, on the Blender render | 1.4.0 | 0.025–0.098° | 0.370–0.395 mm | 1.09–1.13 mm |
| | 1.5.0 | 0.018–0.065° | 0.056–0.085 mm | 0.046–0.091 mm |

On the detected pixels the rest is the detection's: the target's mean reprojection error is
0.26 px and the hand-eye 0.029° and 0.29 mm off on both builds, which a plane inherits. No gate
applies to detected observations.

## The render

The laser compositor (`etendue-synth::laser_render::cover`), on a synthetic pass set: the
camera on the target's normal, the laser 15° off it, cover 1.55 mm of index 1.5, paper 0.4,
ink 0.1.

| Check | Result |
|---|---|
| the line's centroid against the ground truth's `pattern` pixel | within 0.02 px (the top-face pixel is more than 1 px away) |
| line flux over ink / over paper | the reflectances' ratio, 0.25, to 1e-6 |
| line flux over paper against `ρ/π · E · (1 − R(θ_l)) (1 − R(θ_v)) / n²` | within 1 % |
| under `cover_top`: flux over ink / over paper | 1 to 1e-6 (as before) |
| top-face return of a polished (`clear`) cover | 0 |
| top-face return of an anti-glare top, lobe 2° / 5° / 10° / 20° / 40° (FWHM), against the line over paper | 0.040 / 0.22 / 0.63 / 0.95 / 0.61, centred on the top-face position within 0.05 px |

`etendue render` of the private six-camera cell (Blender 5.2.2, one camera, 16 samples, a smoke
run): the stripe is bright over paper and dim over ink, where it was uniform before.

### Against the real frames

| | real frames (aggregates) | etendue |
|---|---|---|
| line flux over black ink / over white | 0.19–0.26 | the stated reflectances' ratio (0.125 in the private cell) |
| top-face return | a shoulder, 3–4 % of the white-ink return; no separate line | 0 for `clear`; the finish's GGX lobe for `anti_glare` |
| pattern lit beside the line | to ±3 mm at 0.3–0.7 % of the peak | not drawn |

- **The top-face return is not reproduced for a clear cover.** It is derived from the cover's
  Fresnel reflectance and its finish's lobe (the GGX lobe the renderer gives the glass), with no
  tuned constant. A polished face has no lobe, so its return away from the mirror direction is
  zero. An anti-glare lobe of 5° or more is far stronger than 3–4 % at 15° of triangulation; a
  2° lobe gives 4 % there, and the value depends steeply on the angle. The real shoulder is
  residual scatter of a nominally clear face, which `SurfaceSpec` cannot state: a `clear`
  finish has no lobe, and stating a narrow `anti_glare` lobe with `laser_scatter = pattern`
  to imitate it would be a fit, not a measurement.
- **The black-to-white ratio is the reflectances'.** The real ratio is higher than the cell's
  stated 0.125. The missing top-face return and halo both add light over black ink; the stated
  reflectances were not fitted to laser frames either.
- **The halo is not drawn**: the light the top face sends back down inside the glass
  (Saunderson's series) lands millimetres from a line a fraction of a millimetre wide.

## What is assumed, not measured

- **The default.** A `clear` cover scatters on the pattern, an `anti_glare` one on its top. The
  real study covers a clear cover only. An anti-glare glass also passes most of the light to the
  pattern; where its line is seen was not measured. `laser_scatter` states it either way.
- **One slab.** A reader's front is a stack; one cover of the total solid thickness stands for
  it (calibration-rs's analysis, to about 2 µm).
- **The fan's spread across the cover** is left out of the irradiance (a share `t/r` of it,
  under 2 % at 100 mm). The geometry has it.
- **The stripe's ends.** The stripe is cut to the target's extent on the top face, and points
  that refract past the extent are dropped; within a cover's thickness of the edge the stripe
  can be short by a millimetre.
- **No laser frames were detected here.** The plane study uses exact pixels. On black ink the
  real line's centre moves 0.15–0.23 px toward the top-face return; etendue's does not, having
  no such return for a clear cover.
