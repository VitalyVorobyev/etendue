# G24.5: the cover study — an E-Ink target's protective cover over the light table

- **G24.5** (P24f) is a characterisation: no threshold. It asks what a protective cover on an
  E-Ink calibration target does to detection and calibration over the recommended light table
  (a flat Lambertian annulus, r 125–350 mm, the cameras looking up through its hole, the target
  0.1–0.16 m above it and tilted up to about 20°).
- **Noise or physics?** P24d's failure under a 1.6 mm clear cover (one camera's detections 4.2 px
  RMS from the truth, no calibration) was **render noise**, not the cover's physics. It
  reproduces only at 256 samples per pixel with the sensor's noise on, and only through one image
  of one camera, 43 % of whose features lie in the table's mirror image: 39 rings assigned to the
  wrong ring there wreck the calibration, and without that image it converges. With the sensor's
  noise off at 256 samples, or at 1024 samples with or without it, no detection is more than 1 px
  off and the calibration converges (hand-eye 0.036–0.038 mm, 0.0026–0.0054°). Rendered to
  convergence, the clear cover's detections are as accurate as the bare target's (0.024 px), in
  the glare as out of it.
- **The study's answer:** over this table an E-Ink target under a clear or anti-glare cover
  calibrates as well as the bare one, provided the calibration models the cover (stated or
  estimated). What the cover costs is features and light, not accuracy; ignoring it costs ten
  times the hand-eye error. See "Findings".
- Measured: 2026-12-12, etendue commit `f03a48b` (the `etendue` binary: replay, render; rebuilt
  at `cd9ab5f`, the same non-test code, for the last two cells) with the harnesses of this branch
  (`p24f/cover-study`, test-only modules `real::replay::glare` and `real::replay::recalibrate`,
  commits `cc30c0c`, `cd9ab5f`), calibration-rs 1.1.0, Blender 5.2.2 (Cycles, Metal, Apple M4
  Pro), adaptive sampling off.

## The cell

- **Rig:** the six-camera tilted rig (plain ring grid, eye-to-hand, 19 views), replayed from its
  real calibration (G24.4's truth). Its cameras sit on a circle about 66 mm in radius, each tilted
  about 22.5° from the rig's mean axis, inside the table's hole; the target's centre is
  0.11–0.16 m above the table, tilted up to 20.5°, and no view's target reaches the table.
- **Base cell:** `examples/cell_table.json`: the 125–350 mm table at 2 W (radiance
  1.90 W/(m²·sr)), `placement: auto`, 405 nm, the E-Ink surface (white 0.20, black 0.025, a
  specular front of n = 1.57 with a 15° lobe), f/4, the generic 5 µm sensor (20 000 e⁻ well,
  7 e⁻ read noise), automatic exposure filling 70 % of the well at the 99.9th percentile, 8 bits.
- **Covers** (n = 1.5): none, 0.7 mm clear, 1.6 mm clear, 1.6 mm anti-glare (a 15° lobe, the
  library preset's).
- **The calibration's cover model:** `none`, `stated`, `estimate` (`--cover-model`; for the other
  two models the replay's own images are calibrated again by `real::replay::recalibrate`, from
  its detection cache, so the three share one render).
- **Cross-checks:** table outer radius 200 mm against 350 mm at the same radiance (0.456 W
  against 2 W), and the radiance at 0.5×, 1× and 2× (1, 2, 4 W on the 350 mm table), each
  without a cover and under the 1.6 mm clear one.

The cells are written inline (`surface` with its `cover`); the base is `examples/cell_table.json`
with only the factors above changed.

## Procedure

```bash
# the truth: the real run, as for G24.4 (ids and configuration in the git-ignored local/)
etendue real calibrate <rig> --config <changes> --device-spec <spec> -o runs/<rig>
# one replay per cell (images, calibration with the cell's cover stated, replay_report.json)
etendue real replay runs/<rig> --cell <cell.json> --samples <spp> -o replay/<cell>
# the same images calibrated with another cover model (none, stated, estimate)
ETENDUE_REPLAY_OUT=replay/<cell> ETENDUE_REPLAY_RUN=runs/<rig> ETENDUE_REPLAY_COVER_MODEL=<model> \
  cargo test --release -p etendue-cli --lib replay::recalibrate -- --ignored --nocapture
# the glare: which features the table's mirror image covers, and the detector in and out of it
ETENDUE_REPLAY_OUT=replay/<cell> cargo test -p etendue-cli --lib replay::glare -- --ignored --nocapture
#   ETENDUE_GLARE_IMAGES=<dir> ETENDUE_GLARE_PAIR=<dir at another seed>: another render of some views,
#   and its white patch's noise (task 1's ladder); ETENDUE_GLARE_LOBE_DEG=<half-angle>: an anti-glare lobe
# task 1's ladder: some views rendered again from the replay's scene, at its exposure, two seeds
etendue render replay/<cell>/scene.json <baked, two captures> --photometric <photometric.json, fixed exposure> \
  --samples <spp> --seed <0|1> --camera <id> --ambient 0 -o <dir>
```

- **In the glare** (`real::replay::glare`): a feature whose camera ray (from the entrance pupil to
  the point a cover's thickness above it), reflected off the target's plane, lands on the table's
  annulus. The refraction moves where the ray meets the top face by about a millimetre; the table
  is hundreds of millimetres wide.
- **Detection error:** each detected feature against its true pixel, the ground truth including
  the refraction (`seen_through`); **gross:** more than 1 px off.
- **White-patch noise** (task 1): two seeds of the same render, `√(Σ(a − b)²/2n)/mean(a)` over the
  paper about the features out of the glare (in each feature's window, half the feature spacing
  wide, the pixels at or above its 75th percentile), in 8-bit DN with the sensor's noise off.

## Task 1: render noise or physics

### The whole replay, 1.6 mm clear cover, cover stated

All 19 views × 6 cameras (76 427 features visible), the base cell under the 1.6 mm clear cover.
"In the glare" are the 30.9 % of the visible features that the table's mirror image covers.

| Samples | Sensor noise | Found / visible | Detection RMS, out / in the glare | Gross (> 1 px) | Reprojection RMS | Hand-eye | Rig position | Wall time |
|---|---|---|---|---|---|---|---|---|
| 256 | off | 55 251 (72.3 %) | 0.057 / 0.065 px | 0 | 0.057 px | 0.0054°, 0.036 mm | 0.023 mm | 13 min |
| 256 | on | 55 421 (72.5 %) | 0.056–0.058 px; one camera 1.41 / 7.72 px | **39, one view** | **15.2 px (diverged)** | 12.3°, 47.8 mm | 27.5 mm | 13 min |
| 1024 | off | 53 622 (70.2 %) | 0.037 / 0.038 px | 0 | 0.034 px | 0.0033°, 0.036 mm | 0.020 mm | 32 min |
| 1024 | on | 53 731 (70.3 %) | 0.038 / 0.039 px | 0 | 0.035 px | 0.0026°, 0.038 mm | 0.026 mm | 30 min |
| bare (G24.4's characterisation) | on, 256 | 57 770 / 77 013 (75.0 %) | 0.025–0.026 px | — | 0.021 px | 0.0044°, 0.050 mm | 0.023 mm | |

- **The failure reproduces at 256 samples with the sensor's noise on, and only there**: one
  camera's detections are 4.21 px RMS from the truth, as in P24d's run (4.2 px), the others
  0.058–0.060 px. All 39 gross detections are in one image of that camera, whose features are
  43 % in the glare: 440 of its 783 rings are found and 39 of them are assigned to the wrong ring,
  about 64 px RMS from their true pixels. The other 113 images have no detection more than 1 px
  off. P24d's run stopped at Zhang's initialisation; this one (the same seeds, the GPU's
  run-to-run differences aside) ends at 15 px with every camera's intrinsics wrong.
- **That one image is the whole failure.** Calibrating the same detections with it replaced by a
  blank image (54 613 features) converges: reprojection 0.057 px, hand-eye 0.0060° and 0.044 mm,
  rig position 0.024 mm, the noise-off run's numbers. 39 misassigned features of 55 421 wreck the
  rig hand-eye calibration (finding 5).
- **At 1024 samples** the same cell, sensor noise on, calibrates as well as the bare one: hand-eye
  0.038 mm and 0.0026° (bare 0.050 mm, 0.0044°), rig position 0.026 mm.
- **Fewer features at every sample count** than bare (70–72 % against 75 %); the glare and the
  darker print cost features, not accuracy (below).

### The ladder: four views, 256 to 16 384 samples

Two captures × two cameras of the same cell, sensor noise off, rendered again from the replay's
scene at the replay's exposure, two seeds each: one view with no feature in the glare, three
with 43–62 % in it (2 948 features visible, 46 % in the glare).

| Samples | White-patch noise | Found / visible | Detection RMS, out / in the glare | Gross | Render time per image |
|---|---|---|---|---|---|
| 256 | 10.2 % | 2 535 / 2 948 | 0.058 / 0.055 px | 0 | 2 s |
| 1 024 | 5.1 % | 2 513 | 0.037 / 0.031 px | 0 | 11 s |
| 4 096 | 2.6 % | 2 470 | 0.025 / 0.025 px | 0 | 50 s |
| 16 384 | 1.35 % | 2 483 | 0.024 / 0.024 px | 0 | 200 s |

- The noise falls as 1/√spp. The sensor's own shot noise on this paper (about 100 DN of 255,
  7 800 e⁻) is 1.1 %: the render reaches it at about 16 000–25 000 samples per pixel.
- **The detection converges by 4 096 samples to 0.024–0.025 px, in the glare as out of it: the
  bare target's level** (0.025 px, G24.4's characterisation). Under the table's mirror image, the
  clear cover costs contrast and some features, but the rings that are found are found as
  accurately as on the bare target.
- At 256 samples the render's noise (10 %) adds about 0.05 px to every detection; at 1 024, about
  0.028 px (in quadrature).

### The "direct" cover transport: evaluated, dropped

The deferred biased option (g24_3_cover.md, "Recommendation on the caustic path") was prototyped
in the Blender script (not kept): the cover's glass stays glass for camera and glossy rays (the
refraction of the view and the reflection off the top face unchanged), and is a straight pass
for shadow and diffuse rays, weighted by the Fresnel transmittance of one air–glass interface at
the ray's angle (Fresnel nodes, the back face's index inverted). The pattern is then lit by
next-event estimation, as if bare. Against the caustic path at 4 096 samples (two seeds), on two
captures × two cameras, over the paper (the brightest quarter of the target's pixels out of the
glare and 10 mm inside the slab's edge) and the ink (the darkest tenth):

| | Paper | Ink | Noise at 1 024 samples |
|---|---|---|---|
| caustic, 4 096 samples (the reference) | 0.0712–0.0742 | 0.0081–0.0084 | 7.4 % (3.7 % at 4 096), per render pixel |
| direct, Fresnel-weighted | **+101.6 to +102.0 %** | **+122.2 to +123.0 %** | 3.1 % |
| direct, Fresnel-weighted and ÷ n² | **−10.07 to −10.27 %** | −0.20 to +0.16 % | |

- **Cycles scales no radiance where a camera ray enters the glass**; on the caustic path the
  diffuse ray's exit refraction carries the 1/n² by which the radiance of the print in the glass
  falls on leaving it. Skipping that path leaves the direct render n² = 2.25 too bright, exactly
  (ink +122 %). That is compensable by a documented factor.
- **What is left is the light the top face reflects back onto the print** (total internal
  reflection of the light the print scatters into the glass, about 60 % of it at n = 1.5). It
  brightens the paper by 11 % and the ink, a ring between paper, hardly at all: a local,
  pattern-dependent gain, not a factor. The direct transport therefore misses the paper's level
  by 10 % and the paper-to-ink contrast with it, ten times the 1 % bound. **Dropped**: the study
  uses the caustic path with enough samples. Feature positions were not compared once the level
  failed.
- It is not much faster either: 3.1 % noise at 1 024 samples, against 3.7 % for the caustic path
  at 4 096. Next-event estimation through the cover converges about five times faster here, not
  the 100× a bare target's numbers suggested.
- G24.3 (i) and (ii) were not re-run: nothing that renders was changed.

### The answer, and the samples for the study

- **Render noise, not the cover's physics.** Converged, the clear cover's detections are as
  accurate as the bare target's (0.024 px), in the glare as out of it, with no gross detection.
  The failure needs 256 samples, whose 10 % noise per pixel is ten times a real sensor's, and the
  sensor's noise on top.
- **The study renders at 1 024 samples** (5 % render noise, about 30 min per covered replay, 50
  for anti-glare): no gross detection on the ladder or the whole replay, and the calibration
  converges. Its detection RMS is about 0.013 px above the converged value (0.037 against
  0.024 px), so detection RMS and the calibration errors that follow from it are upper bounds;
  the found fractions, the levels, the contrast and the exposure are not affected. A whole
  covered replay at 4 096 samples (about two hours) was not run; the ladder stands for it.

## The glare's geometry

The cover's top face is a weak mirror (4 % at normal incidence for n = 1.5, 4–5 % at 25–45°
from the target's normal). The camera sees, over the print, the mirror image of
what lies in the specular direction: here the table, a bright annulus with a dark hole. A camera
at the entrance pupil E, a table point Q and the target's plane Π: Q is seen at the point S of Π
where the line from E to Q's mirror image crosses it. With d_E, d_Q the distances of E and Q from
Π and X⊥ the foot of X on Π,

    S = (d_Q · E⊥ + d_E · Q⊥) / (d_E + d_Q).

For a level target and a camera in the table's plane (d_E = d_Q = h), S is the midpoint of E⊥ and
Q⊥: **the table of radii r_in…r_out appears on the target as an annulus of radii r_in/2…r_out/2,
centred halfway between the points above the camera and above the table's centre, whatever the
height.** The hole's image, of radius r_in/2, is the only part of the target with no table behind
it. To keep the glare off a target reaching a from its centre, seen by a camera c off the table's
axis: r_in ≥ 2a + c. A target tilted by τ moves the hole's image by h·sin τ towards the camera and
stretches it on the side that leans down (the book gives the closed form). An anti-glare lobe of
half-width α blurs the image's edges by about α·d_E·d_Q/(d_E + d_Q), α·h/2 for a level target.

On this station the cameras are 66 mm off the axis and the table's hole is 125 mm in radius: a
glare-free view needs a target within (125 − 66)/2 ≈ 30 mm of its centre, far smaller
than the board. The glare harness, which traces the actual rays (each camera's pose, the tilted
target, the cover's thickness), finds **31 % of the visible features in the table's mirror image**
(28–34 % per camera; 1 of the 114 images has none, 3 more than 75 %). The bare E-Ink surface has
a specular front too (n = 1.57, a 15° lobe): it mirrors the same table, blurred, over the same
31 % of the features.

## The study

1 024 samples per pixel, the sensor's noise on, every cell a whole replay (19 views × 6 cameras).
Errors against the truth: intrinsics as the worst camera's `fx`/`fy` and `cx`/`cy`; camera in the
rig as the worst camera's rotation and translation; the hand-eye as gated in G24.4 (its
translation carries the rotation error times the 0.39 m lever arm); the rig position, free of the
lever arm. No cell saturates a pixel, and every calibration converges.

### The cover, stated to the calibration (125–350 mm table, 2 W)

| Cover | Exposure | Paper / ink (DN) | Michelson | Found / visible | Detection RMS | Reprojection RMS | `fx`,`fy` / `cx`,`cy` | Camera in rig | Hand-eye | Rig position |
|---|---|---|---|---|---|---|---|---|---|---|
| none | 58–60 ms | 135–140 / 36–39 | 0.56–0.58 | 57 702 / 77 013 (74.9 %) | 0.024–0.025 px | 0.019 px | 0.14 / 0.26 px | 0.015°, 0.026 mm | 0.0045°, 0.051 mm | 0.025 mm |
| 0.7 mm clear | 84–87 ms | 101–109 / 30–35 | 0.51–0.54 | 55 467 / 76 767 (72.3 %) | 0.036–0.039 px | 0.034 px | 0.18 / 0.26 px | 0.013°, 0.025 mm | 0.0029°, 0.039 mm | 0.024 mm |
| 1.6 mm clear | 83–86 ms | 98–106 / 29–34 | 0.52–0.55 | 53 731 / 76 427 (70.3 %) | 0.037–0.039 px | 0.035 px | 0.17 / 0.22 px | 0.012°, 0.025 mm | 0.0026°, 0.038 mm | 0.026 mm |
| 1.6 mm anti-glare | 94–99 ms | 116–125 / 41–46 | 0.46–0.48 | 56 841 / 76 427 (74.4 %) | 0.050–0.056 px | 0.029 px | 0.11 / 0.14 px | 0.010°, 0.025 mm | 0.0019°, 0.024 mm | 0.015 mm |

(The covers refract a few features out of the image, hence the fewer visible.)

### Where the features are lost: in and out of the table's mirror image

| Cover | Features in the glare | Out: found, RMS | In: found, RMS |
|---|---|---|---|
| none (the display's own glossy front mirrors the table, blurred) | 31.3 % | 77.7 %, 0.024 px | 68.8 %, 0.026 px |
| 0.7 mm clear | 31.1 % | 75.9 %, 0.037 px | 64.1 %, 0.039 px |
| 1.6 mm clear | 30.9 % | 74.2 %, 0.038 px | 61.5 %, 0.039 px |
| 1.6 mm anti-glare | 30.9 % (50.0 % within its 7.5° half-lobe) | 76.7 %, 0.047 px | 69.2 %, 0.065 px |
| 1.6 mm clear, 200 mm table | 23.3 % | 70.6 %, 0.039 px | 54.3 %, 0.039 px |

No detection in any of these is more than 1 px from its truth.

### The calibration's cover model (the same images, calibrated three ways)

| Cover | Model | Reprojection RMS | `fx`,`fy` / `cx`,`cy` | Camera in rig | Hand-eye | Rig position | Thickness |
|---|---|---|---|---|---|---|---|
| 0.7 mm clear | none | 0.053 px | 1.81 / 1.17 px | 0.024°, 0.177 mm | 0.0130°, 0.149 mm | 0.121 mm | |
| | stated | 0.034 px | 0.18 / 0.26 px | 0.013°, 0.025 mm | 0.0029°, 0.039 mm | 0.024 mm | 0.7 mm |
| | estimate | 0.034 px | 0.17 / 0.25 px | 0.013°, 0.025 mm | 0.0029°, 0.038 mm | 0.023 mm | 0.705 mm |
| 1.6 mm clear | none | 0.100 px | 4.13 / 2.36 px | 0.042°, 0.394 mm | 0.0134°, 0.258 mm | 0.268 mm | |
| | stated | 0.035 px | 0.17 / 0.22 px | 0.012°, 0.025 mm | 0.0026°, 0.038 mm | 0.026 mm | 1.6 mm |
| | estimate | 0.035 px | 0.16 / 0.21 px | 0.012°, 0.026 mm | 0.0026°, 0.037 mm | 0.024 mm | 1.609 mm |
| 1.6 mm anti-glare | none | 0.095 px | 4.01 / 2.16 px | 0.040°, 0.408 mm | 0.0208°, 0.272 mm | 0.244 mm | |
| | stated | 0.029 px | 0.11 / 0.14 px | 0.010°, 0.025 mm | 0.0019°, 0.024 mm | 0.015 mm | 1.6 mm |
| | estimate | 0.029 px | 0.17 / 0.19 px | 0.0096°, 0.023 mm | 0.0018°, 0.030 mm | 0.021 mm | 1.560 mm |

With the sensor's noise off (task 1's 1 024-sample run) the 1.6 mm clear cover gives the same:
`none` 0.100 px and 0.250 mm, `estimate` 1.608 mm.

### The table's size, at the same radiance (1.90 W/(m²·sr))

| Cover | Outer radius | Exposure | Paper / ink (DN) | Michelson | Found / visible | Reprojection RMS | Hand-eye | Rig position |
|---|---|---|---|---|---|---|---|---|
| none | 350 mm (2 W) | 58–60 ms | 135–140 / 36–39 | 0.56–0.58 | 74.9 % | 0.019 px | 0.0045°, 0.051 mm | 0.025 mm |
| none | 200 mm (0.456 W) | **100 ms, clamped** | 128–132 / 37–41 | 0.53–0.55 | 74.9 % | 0.019 px | 0.0049°, 0.053 mm | 0.025 mm |
| 1.6 mm clear | 350 mm | 83–86 ms | 98–106 / 29–34 | 0.52–0.55 | 70.3 % | 0.035 px | 0.0026°, 0.038 mm | 0.026 mm |
| 1.6 mm clear | 200 mm | **100 ms, clamped** | 71–77 / 21–27 | 0.48–0.54 | 51 084 (66.8 %) | 0.036 px | 0.0034°, 0.044 mm | 0.030 mm |

### The table's power, automatic exposure (at most 100 ms)

| Cover | Power | Exposure | Paper / ink (DN) | Michelson | Found / visible | Reprojection RMS | Hand-eye | Rig position |
|---|---|---|---|---|---|---|---|---|
| none | 1 W (0.5×) | **100 ms, clamped** | 116–118 / 31–33 | 0.56–0.58 | 57 743 (75.0 %) | 0.019 px | 0.0044°, 0.050 mm | 0.024 mm |
| none | 2 W | 58–60 ms | 135–140 / 36–39 | 0.56–0.58 | 57 702 (74.9 %) | 0.019 px | 0.0045°, 0.051 mm | 0.025 mm |
| none | 4 W (2×) | 29–30 ms | 135–140 / 36–39 | 0.56–0.58 | 57 599 (74.8 %) | 0.019 px | 0.0044°, 0.050 mm | 0.025 mm |
| 1.6 mm clear | 1 W | P1_ROW
| 1.6 mm clear | 2 W | 83–86 ms | 98–106 / 29–34 | 0.52–0.55 | 53 731 (70.3 %) | 0.035 px | 0.0026°, 0.038 mm | 0.026 mm |
| 1.6 mm clear | 4 W | P4_ROW

## Findings

1. **P24d's failure was render noise, not the cover** (task 1 above). At 256 samples a covered
   render's paper is 10 % noise per pixel, ten times a real sensor's shot noise; with the
   sensor's noise on top, one image's rings in the table's mirror image get misassigned. Rendered
   to convergence the clear cover's detections are as accurate as the bare target's, in the glare
   as out of it. Covered replays need 1 024 samples per pixel or more; 4 096 for detection
   accuracy within 0.001 px of converged.
2. **Model the cover.** Ignored, the cover's refraction goes into the intrinsics (worst `fx`, `fy`
   1.8 px off for 0.7 mm, 4.0–4.1 px for 1.6 mm), the reprojection RMS triples (0.053–0.100 px
   against 0.029–0.035), and the hand-eye and the rig's position are 0.15–0.27 mm off, five to ten
   times the modelled cover's. `stated` and `estimate` give the same calibration. The estimate
   recovers a clear cover's thickness to 0.7 % (0.705 and 1.609 mm); the anti-glare cover's comes
   out 2.5 % thin (1.560 mm), with no cost to the rest (finding 4).
3. **What a cover costs is features and light, not accuracy.**
   - Features: 74.9 % of the visible ones are found on the bare target, 72.3 % under 0.7 mm clear,
     70.3 % under 1.6 mm clear. The loss is mostly in the table's mirror image (68.8 % found
     there bare, 61.5 % under 1.6 mm clear), a little outside it (77.7 % to 74.2 %).
   - Light: the print under glass is about half as bright (the book's camera-equation page); the
     automatic exposure, set by the brightest pixels, which under a cover are the glare, grows
     1.4 times (59 to 84 ms), so the paper ends a quarter darker (135–140 to 98–106 DN). The
     contrast hardly moves (Michelson 0.57 to 0.53).
   - Accuracy, with the cover modelled: hand-eye 0.024–0.039 mm against the bare target's
     0.051 mm, the rig's position 0.015–0.026 mm against 0.025 mm, camera in rig 0.025 mm for
     all. The covered cells are not better than the bare one: the four bare runs differ by
     0.004 mm among themselves, and these errors are what the detector's small biases leave (G24.4,
     the three-camera rig); they are not worse.
4. **The anti-glare cover loses no features** (74.4 %, 69.2 % in the table's mirror image): its
   15° lobe spreads the table's image over half the target (50 % of the features within the
   lobe's half-width), so nowhere is the glare as bright as on clear glass. The contrast is the
   lowest (Michelson 0.47: the spread glare lifts the ink everywhere) and the exposure the
   longest (94–99 ms). Its detections lie 0.050–0.056 px from the smooth-cover truth, yet they
   reproject at 0.029 px, below the clear covers': most of that offset is the same in every
   view, which the calibration takes as a slightly thinner cover (the estimate's 1.560 mm). Its
   calibration is the study's best (hand-eye 0.024 mm, rig position 0.015 mm). Over this table,
   anti-glare is the better cover.
5. **calibration-rs: one image's misassigned rings wreck a 114-image rig hand-eye.** In the
   256-sample run of the 1.6 mm clear cover, 39 rings of one image (of 55 421 features) are
   assigned to the wrong ring, about 64 px from their truth; calibration-rs 1.1.0 ends at 15 px
   RMS with every camera's intrinsics wrong (P24d's run of the same cell stopped at Zhang's
   initialisation). The same detections with that image blanked converge to 0.057 px and
   0.044 mm. Minimal reproduction (local, the data is private): `etendue real replay` of the
   six-camera rig in `examples/cell_table_cover.json` at `--samples 256` (sensor noise on), then
   the replay's `dataset/` calibrated as is (`recalibrate`, `stated`) and with that one image
   replaced by a black one. A finding for the user: the detector's ring assignment and the
   pipeline's lack of a residual screen before the joint solve both play a part; nothing was
   changed upstream.
6. **A smaller table is worse.** At the same radiance the 200 mm table moves less of its mirror
   image onto the target (23.3 % of the features against 30.9 %), but gives too little light: the
   exposure clamps at 100 ms, the covered paper falls to 71–77 DN, and fewer features are found
   (66.8 % against 70.3 %), in the glare as out of it. The calibration is unchanged (hand-eye
   0.044 mm, rig position 0.030 mm). What would take the glare off the target is a larger hole,
   not a smaller table: r_in ≥ 2a + c (above), out of reach for this board and station.
7. **The power** is absorbed by the automatic exposure while it is not clamped: at 4 W the
   images are those of 2 W at half the exposure. At 1 W the exposure clamps at 100 ms: bare, the
   paper falls to 116–118 DN and nothing is lost; P1_FINDING
8. **The "direct" cover transport is not worth adding** (task 1): 10 % low on the paper after
   its exact n² correction, and only about five times faster.

## What to conclude about covering an E-Ink target over this table

An E-Ink target under a protective cover calibrates this rig as well as the bare target, clear
or anti-glare, 0.7 or 1.6 mm, as long as the calibration is told about the cover (`stated`) or
estimates it (`estimate`; it recovers the thickness). Expect a few percent fewer features
(mostly where the table's mirror image falls), a quarter less paper level at the automatic
exposure, and, with a clear cover, rings near the mirror image's edges that a noisy image can
misassign (finding 5): keep the exposure up and the table's power where the exposure does not
clamp. An anti-glare finish loses no features and gave the best calibration here. Ignoring the
cover is the one thing that costs accuracy: 0.15–0.27 mm in the hand-eye and the rig.

## Cost

| Run | Wall time (Apple M4 Pro, Metal) |
|---|---|
| the real run (`real calibrate`) | 6 min |
| a replay, 1 024 samples: bare / clear cover / anti-glare | 24–26 / 29–32 / 42 min |
| a replay, 256 samples, clear cover | 13 min |
| another cover model on a replay's detections (`recalibrate`) | 12–22 s |
| the glare harness | under a minute |
| task 1's ladder, per image: 256 / 1 024 / 4 096 / 16 384 samples | 4 / 13 / 50 / 200 s |
| the direct-transport prototype, 4 images at 1 024 samples | 56 s (caustic: 4 images at 4 096, 265–400 s) |

The whole study took about 6.5 hours of rendering. Renders dominate; the calibration of a replay is about
6 minutes of it.

## Limits

- **One rig, one station, one board**, the six-camera tilted rig's; numbers are aggregates over
  its 19 views and 6 cameras.
- **1 024 samples is render-noise-limited**: about 5 % per pixel on the paper, against the
  sensor's 1.1 %. Detection RMS (0.037 px against a converged 0.024) and the calibration errors
  that follow are upper bounds; a real camera would see the converged numbers. The found
  fractions, the levels, the contrast and the exposures are not affected.
- **One render per cell.** The four bare runs' hand-eye (0.050–0.053 mm) and rig position
  (0.024–0.025 mm) give a sense of the spread from run to run.
- **The anti-glare lobe** is the library preset's (a 15° lobe on the top face); the ground truth
  refracts through a smooth face, so the anti-glare's detection RMS against it mixes the finish's
  real displacement with the detector's error.
- **The cover is in optical contact with the print** (no air gap), as the cell's cover is defined.
- **The sensor is the generic one** (`examples/cell_table.json`), not the real cameras'.
