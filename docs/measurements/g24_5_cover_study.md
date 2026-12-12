# G24.5: the cover study — an E-Ink target's protective cover over the light table

- **G24.5** (P24f) is a characterisation: no threshold. It asks what a protective cover on an
  E-Ink calibration target does to detection and calibration over the recommended light table
  (a flat Lambertian annulus, r 125–350 mm, fixed to the rig with the cameras looking up through
  its hole, the target 0.11–0.19 m above it and tilted up to about 20°).
- **Every number here is on the six-camera tilted rig's eye-in-hand truth** (G24.4). The study
  was first run on its eye-to-hand calibration, the wrong mode for this rig: see "First measured
  on a wrong-mode truth".
- **Noise or physics?** Neither the render's noise nor the cover's optics as such. P24d's
  failure under a 1.6 mm clear cover came back, on the real geometry, as a random failure of the
  plain ring grid's anchoring in one view, where the cover mirrors the table's edge across the
  grid's anchor dots: the detector anchors the grid wrongly (every ring of the view misassigned,
  scattered over hundreds of pixels), anchors nothing, or anchors right, depending on the
  render's and the sensor's noise, at 256 samples per pixel as at 4 096 (camera 1's view,
  rendered ten times: wrong 3 times, nothing anchored 5 times, right twice). One such image
  wrecks the rig hand-eye; with the 3 affected images of 114 left out the calibration
  matches the bare target's. The bare target never failed so.
- **The coded ring grid had no such failure:** the same rig's coded dataset under the same
  1.6 mm clear cover found no gross detection in any of its 120 images and calibrated as its bare
  replay did (each ring carries its own code, so there is no anchor to misplace). One render per
  cell is consistent with immunity, not a proof of it. The plain grid's risk, measured: 3 of its
  114 images under that cover had gross detections, and its worst view was anchored wrongly in 3
  of 10 renders.
- **The study's answer:** over this table an E-Ink target under a clear or anti-glare cover
  calibrates as well as the bare one, provided the calibration models the cover (stated or
  estimated) and no image is misassigned. What the cover costs is features and light; ignoring
  it costs 6 to 24 times the hand-eye angle. See "Findings".
- Measured: 2026-12-12, etendue commit `55fcad6` (the `etendue` binary: replay, render) with the
  test-only harnesses of `p24f/cover-study` at `8778209` (`real::replay::glare`,
  `real::replay::recalibrate`, `real::replay::geometry`), calibration-rs 1.1.0, Blender 5.2.2
  (Cycles, Metal, Apple M4 Pro), adaptive sampling off.

## The cell

- **Rig:** the six-camera tilted rig (plain ring grid, eye-in-hand, 19 views), replayed from its
  real calibration (G24.4's truth); the coded ring grid's dataset of the same rig (20 views) in
  two cells. Its cameras sit on a circle about 64 mm in radius, each tilted about 22.5° from the
  rig's mean axis, inside the table's hole.
- **The table** is fixed to the rig at its station (an explicit placement `{"frame": "rig",
  "pose": …}`: the cameras' entrance-pupil centroid at the table's centre, their mean axis along
  its normal), as the light would be on an eye-in-hand rig. (`placement: auto` refuses an
  eye-in-hand rig.) The target's centre is then 0.11–0.19 m above the table (median 0.15 m),
  tilted up to 20.5°, and no view's target reaches the table.
- **Base cell:** `examples/cell_table.json` with that placement: the 125–350 mm table at 2 W
  (radiance 1.90 W/(m²·sr)), 405 nm, the E-Ink surface (white 0.20, black 0.025, a specular front
  of n = 1.57 with a 15° lobe), f/4, the generic 5 µm sensor (20 000 e⁻ well, 7 e⁻ read noise),
  automatic exposure filling 70 % of the well at the 99.9th percentile, 8 bits, sensor noise on,
  1 024 samples per pixel.
- **Covers** (n = 1.5): none, 0.7 mm clear, 1.6 mm clear, 1.6 mm anti-glare (a 15° lobe, the
  library preset's).
- **The calibration's cover model:** `none`, `stated`, `estimate` (`--cover-model`; the replay
  calibrates with `stated`, and its images are calibrated again with the other two by
  `real::replay::recalibrate`, from its detection cache, so the three share one render).
- **Not re-run on this truth:** the table's size (200 mm outer radius) and power (0.5×, 2×);
  their wrong-mode results are in the last paragraph but one.

## Procedure

```bash
# the truth: the real run, eye-in-hand (ids and configuration in the git-ignored local/)
etendue real calibrate <rig> --config <changes> --device-spec <spec> -o runs/<rig>
# the station in the rig, for the cell's table placement
ETENDUE_REPLAY_RUN=runs/<rig> cargo test -p etendue-cli --lib replay::geometry::the_station_in_the_rig -- --ignored --nocapture
# one replay per cell (images, calibration with the cell's cover stated, replay_report.json)
etendue real replay runs/<rig> --cell <cell.json> --samples 1024 -o replay/<cell>
# the same images calibrated with another cover model (none, stated, estimate)
ETENDUE_REPLAY_OUT=replay/<cell> ETENDUE_REPLAY_RUN=runs/<rig> ETENDUE_REPLAY_COVER_MODEL=<model> \
  cargo test --release -p etendue-cli --lib replay::recalibrate -- --ignored --nocapture
# the glare: which features the table's mirror image covers, the detector in and out of it, per view
ETENDUE_REPLAY_OUT=replay/<cell> ETENDUE_GLARE_VIEWS=1 cargo test -p etendue-cli --lib replay::glare -- --ignored --nocapture
#   ETENDUE_GLARE_IMAGES=<dir>: another render of some views; ETENDUE_GLARE_LOBE_DEG=<half-angle>: an anti-glare lobe
# the real images: their detections against the truth at the recorded poses, and per view
ETENDUE_REPLAY_RUN=runs/<rig> ETENDUE_GEOMETRY_VIEWS=1 cargo test -p etendue-cli --lib replay::geometry -- --ignored --nocapture
```

- **In the glare** (`real::replay::glare`): a feature whose camera ray (from the entrance pupil to
  the point a cover's thickness above it), reflected off the target's plane, lands on the table's
  annulus.
- **Detection error:** each detected feature against its true pixel, the ground truth including
  the refraction; **gross:** more than 1 px off.

## Noise or physics: the misassigned view

The 1.6 mm clear cover, cover stated, the whole replay (114 images), against the bare target:

| | Found / visible | Gross (> 1 px) | Reprojection RMS | Hand-eye | Wall time |
|---|---|---|---|---|---|
| 1.6 mm clear, 256 samples | 62 722 / 90 045 (69.7 %) | 5 | 0.060 px | 0.0024°, 0.021 mm | 18 min |
| 1.6 mm clear, 1 024 samples | 60 382 (67.1 %) | **185, in 3 images** | **23 px (diverged)** | 10°, 67 mm | 37 min |
| the same, those 3 images left out | 58 764 | 0 | 0.033 px | 0.0045°, 0.021 mm | |
| bare, 1 024 samples | 65 266 / 90 795 (71.9 %) | 0 | 0.020 px | 0.0043°, 0.023 mm | 29 min |

(Eye-in-hand, the hand-eye's translation is the rig's position.)

- **Where:** one image of camera 1 has 147 of its 148 found rings misassigned, scattered (their
  offsets spread about 380 px: the grid anchored wrongly, not shifted by a pitch); the same
  capture's camera 5, 33 rings; one more image, 5 rings shifted by one pitch. The view of camera
  1 has 24 % of its features in the glare, and the edge of the table's mirror image runs across
  the grid's anchor dots.
- **How often:** that capture of cameras 1 and 5 rendered again, three seeds at each of 256,
  1 024 and 4 096 samples (sensor noise on). Camera 1: right in 2 of the 9 (381–385 rings,
  both at 256 samples), no grid anchored in 5, misassigned in 2 (148–149 rings, all wrong); with
  the replay's own render, wrong in 3 of 10. Camera 5: right in all 9 (343–374 rings, no gross
  one); wrong in 1 of 10 with the replay's. Each seed gave the same outcome at 1 024 as at 4 096
  samples, where the render has nearly converged: more samples do not remove the failure; the
  view is on a knife edge for the detector's anchoring.
- **The bare target** found 383 rings right in that view, and no gross detection anywhere.
- **Against the real images.** The real run's image of that view gave 192 rings in camera 1;
  camera 5's real image was left out of the real calibration (too few features). The real run
  calibrated at 0.119 px with no residual above 1.4 px: no misassigned image. The real cell had a
  stated 1.5 mm cover but no light table under it, so no mirror image of a table's edge across
  its anchor dots.

## How the replay's images compare with the real ones

Per view (capture × camera), the rings found in the replay against the real run's detections of
the same view (95 views both have; the replay also renders 19 views the real run left out):

| Replay | Found, replay / real: min, 10th pct, median, 90th pct, max | Views with none found |
|---|---|---|
| closure (no table, matte, no noise) | 0, 0, 2.22, 3.32, 3.58 | 15 |
| bare over the table | 0, 0, 2.25, 3.34, 3.61 | 15 |
| 1.6 mm clear | 0, 0, 2.07, 3.20, 3.41 | 15 |

- **In most views the replay finds about twice the real number of rings.** The real images are
  blurred and darker towards the board's far side (each camera's focus and fall-off, which the
  replay's thin lens focused at the median depth does not have); the replay's are sharp across
  the frame. There the replay is the easier image, not the harder one.
- **In 15 of the 95 views, all of cameras 1 and 4, the replay finds no ring at all** where the
  real image gave about 300: the detector finds some 940 ring candidates, anchors no grid, and
  calibration-rs keeps none. It is the same in the closure cell (no table, no cover), so it is
  neither the light nor the cover; the anchor dots are in the frame and sharp. Why the detector
  does not anchor these renders was not identified. Those views are missing from every cell
  alike.

## The glare's geometry

The cover's top face is a weak mirror (4 % at normal incidence for n = 1.5). The camera sees,
over the print, the mirror image of what lies in the specular direction: here the table, a bright
annulus with a dark hole. A camera at the entrance pupil E, a table point Q and the target's
plane Π: Q is seen at the point S of Π where the line from E to Q's mirror image crosses it. With
d_E, d_Q the distances of E and Q from Π and X⊥ the foot of X on Π,

    S = (d_Q · E⊥ + d_E · Q⊥) / (d_E + d_Q).

For a level target and a camera in the table's plane (d_E = d_Q = h), S is the midpoint of E⊥ and
Q⊥: **the table of radii r_in…r_out appears on the target as an annulus of radii r_in/2…r_out/2,
centred halfway between the points above the camera and above the table's centre, whatever the
height.** To keep the glare off a target reaching a from its centre, seen by a camera c off the
table's axis: r_in ≥ 2a + c. An anti-glare lobe of half-width α blurs the image's edges by about
α·d_E·d_Q/(d_E + d_Q). The book's camera-equation page has the tilted target.

On this station the cameras are about 64 mm off the axis and the hole is 125 mm in radius: a
glare-free view needs a target within about 30 mm of its centre, far smaller than the board. The
glare harness, tracing the actual rays (each camera's pose, the tilted target, the cover's
thickness), finds **43 % of the visible features in the table's mirror image** (42–44 % per
camera). The bare E-Ink's glossy front mirrors the same table, blurred, over the same features.

## The study

1 024 samples per pixel, the sensor's noise on, every cell a whole replay. Errors against the
truth: intrinsics as the worst camera's `fx`/`fy` and `cx`/`cy`; camera in the rig as the worst
camera's rotation and translation; the hand-eye (eye-in-hand: its translation is the rig's
position). No cell saturates a pixel.

### The cover, stated to the calibration (125–350 mm table, 2 W)

| Cover | Exposure | Paper / ink (DN) | Michelson | Found / visible | Detection RMS | Reprojection RMS | `fx`,`fy` / `cx`,`cy` | Camera in rig | Hand-eye |
|---|---|---|---|---|---|---|---|---|---|
| none | 56 ms | 136–137 / 41–42 | 0.53 | 65 266 / 90 795 (71.9 %) | 0.026–0.028 px | 0.020 px | 0.16 / 0.24 px | 0.014°, 0.027 mm | 0.0043°, 0.023 mm |
| 0.7 mm clear | 84 ms | 113–114 / 42–44 | 0.44–0.45 | 59 954 / 90 475 (66.3 %) | 0.036–0.040 px | 0.034 px | 0.14 / 0.26 px | 0.014°, 0.026 mm | 0.0034°, 0.018 mm |
| 1.6 mm clear, 3 images left out | 84 ms | 112–114 / 42–44 | 0.44–0.45 | 58 764 / 90 045 (65.3 %) | 0.035–0.040 px | 0.033 px | 0.14 / 0.22 px | 0.011°, 0.025 mm | 0.0045°, 0.021 mm |
| 1.6 mm anti-glare | 94 ms | 125–127 / 51–52 | 0.42–0.43 | 64 783 / 90 045 (71.9 %) | 0.056–0.066 px | 0.031 px | 0.08 / 0.16 px | 0.008°, 0.024 mm | 0.0023°, 0.022 mm |

The 1.6 mm clear cover's own replay diverged (the misassigned images above); its row is the same
detections without them. (The covers refract a few features out of the image, hence the fewer
visible.)

### Where the features are lost: in and out of the table's mirror image

| Cover | Features in the glare | Out: found, RMS | In: found, RMS |
|---|---|---|---|
| none (the display's own glossy front mirrors the table, blurred) | 43.1 % | 73.3 %, 0.027 px | 70.0 %, 0.026 px |
| 0.7 mm clear | 43.0 % | 69.4 %, 0.039 px | 62.1 %, 0.035 px |
| 1.6 mm clear (all 114 images) | 42.8 % | 69.3 % | 63.3 % |
| 1.6 mm anti-glare | 42.8 % (60.8 % within its 7.5° half-lobe) | 74.2 %, 0.053 px | 68.9 %, 0.065 px |

Gross detections: none in any cell but the 1.6 mm clear one (185, in 3 images).

### The calibration's cover model (the same images, calibrated three ways)

| Cover | Model | Reprojection RMS | `fx`,`fy` / `cx`,`cy` | Camera in rig | Hand-eye | Thickness |
|---|---|---|---|---|---|---|
| 0.7 mm clear | none | 0.084 px | 0.92 / 1.02 px | 0.047°, 0.051 mm | 0.0207°, 0.019 mm | |
| | stated | 0.034 px | 0.14 / 0.26 px | 0.014°, 0.026 mm | 0.0034°, 0.018 mm | 0.7 mm |
| | estimate | 0.034 px | 0.13 / 0.25 px | 0.014°, 0.025 mm | 0.0032°, 0.019 mm | 0.707 mm |
| 1.6 mm clear, 3 images left out | none | 0.183 px | 2.70 / 2.59 px | 0.098°, 0.167 mm | 0.0419°, 0.113 mm | |
| | stated | 0.033 px | 0.14 / 0.22 px | 0.011°, 0.025 mm | 0.0045°, 0.021 mm | 1.6 mm |
| | estimate | 0.033 px | 0.13 / 0.21 px | 0.012°, 0.026 mm | 0.0042°, 0.021 mm | 1.610 mm |
| 1.6 mm anti-glare | none | 0.176 px | 2.07 / 2.76 px | 0.163°, 0.251 mm | 0.0546°, 0.066 mm | |
| | stated | 0.031 px | 0.08 / 0.16 px | 0.008°, 0.024 mm | 0.0023°, 0.022 mm | 1.6 mm |
| | estimate | 0.031 px | 0.10 / 0.16 px | 0.011°, 0.022 mm | 0.0037°, 0.020 mm | 1.566 mm |

At 256 samples the 1.6 mm clear cover's replay (all images; none misassigned there) gave, stated:
0.060 px, 0.15 / 0.19 px, hand-eye 0.0024° and 0.021 mm.

### The coded ring grid (the same rig's coded dataset, 20 views; its own replays)

| Cover | Model | Found / visible | In the glare: found | Gross | Reprojection RMS | `fx`,`fy` / `cx`,`cy` | Camera in rig | Hand-eye |
|---|---|---|---|---|---|---|---|---|
| none | stated | 21 490 / 25 217 (85.2 %) | 83.0 % (42.0 % in the glare) | 0 | 0.018 px | 0.47 / 0.38 px | 0.023°, 0.066 mm | 0.0051°, 0.071 mm |
| 1.6 mm clear | none | 20 156 / 25 003 (80.6 %) | 77.5 % (41.7 %) | 0 | 0.163 px | 2.36 / 1.83 px | 0.068°, 0.066 mm | 0.0411°, 0.105 mm |
| | stated | | | | 0.027 px | 0.42 / 0.40 px | 0.027°, 0.065 mm | 0.0070°, 0.057 mm |
| | estimate (1.620 mm) | | | | 0.027 px | 0.41 / 0.38 px | 0.027°, 0.066 mm | 0.0072°, 0.060 mm |

Exposure 56 ms bare and 84 ms covered, paper 136–137 and 114–115 DN, as the plain grid's;
detection RMS 0.059–0.065 px in both. The coded rings' own detector bias (G24.4: its closure
gives 0.066 mm) sets the 0.06–0.07 mm of the rig's position, bare and covered alike.

## Findings

1. **The misassigned view is an anchoring failure of the plain ring grid, not render noise or
   the cover's optics.** Under the 1.6 mm clear cover one view's anchor dots lie on the edge of
   the table's mirror image; its grid was anchored wrongly in 3 of 10 renders of it, at 256 to
   4 096 samples per pixel, and not at all in 5. The 0.7 mm cover's render anchored nothing
   there, the anti-glare's anchored right (389 rings), the bare target's right (383). The real
   cell had no table under its cover, and its real run has no misassigned image.
   The coded ring grid, which needs no anchor, had no gross detection in any of its 120 images
   under the same cover.
2. **calibration-rs: one misassigned image of a plain grid is not screened.** 147 rings of one
   image of 114, all off by hundreds of pixels, take the rig hand-eye to 23 px RMS and 67 mm;
   without the 3 affected images it converges to 0.033 px and 0.021 mm. calibration-rs 1.1.0
   has no residual screen of a view before the joint solve. Minimal reproduction (local; the
   data is private): `etendue real replay` of the six-camera rig in a covered cell over the table
   at 1 024 samples, then `recalibrate` of its `dataset/` as is and with those 3 images replaced
   by black ones. Whether that is an upstream backlog item is the owner's call.
3. **Model the cover.** Ignored, the cover's refraction goes into the intrinsics (worst `fx`,
   `fy` 0.9 px off for 0.7 mm, 2.1–2.7 px for 1.6 mm), the reprojection RMS grows two to six
   times (0.08–0.18 px against 0.03), and the hand-eye angle 6 to 24 times (0.021–0.055°
   against 0.002–0.005°; eye-in-hand, the rig's position moves less: 0.02–0.11 mm). `stated` and
   `estimate` give the same calibration; the estimate recovers a clear cover's thickness to 1 %
   (0.707 and 1.610 mm) and the anti-glare's 2 % thin (1.566 mm).
4. **What a clear cover costs is features and light, not accuracy.**
   - Features: 71.9 % of the visible ones are found on the bare target, 66.3 % under 0.7 mm
     clear, 65–67 % under 1.6 mm clear. The loss is mostly in the table's mirror image (70.0 %
     found there bare, 62–63 % under a clear cover), less outside it (73.3 % to 69.4 %).
   - Light: the print under glass is about half as bright (the book's camera-equation page); the
     automatic exposure, set by the brightest pixels (under a cover, the glare), grows 1.5 times
     (56 to 84 ms), so the paper ends about a sixth darker (136 to 113 DN), and the Michelson
     contrast falls from 0.53 to 0.44.
   - Accuracy, the cover modelled: hand-eye 0.018–0.021 mm and 0.0034–0.0045°, the bare target's
     0.023 mm and 0.0043°.
5. **The anti-glare cover loses no features** (71.9 %, the bare target's; 68.9 % in the table's
   mirror image) and had no anchoring failure: its 15° lobe spreads the table's image over 61 %
   of the target, so no sharp edge crosses the grid. Its contrast is the lowest (Michelson 0.42)
   and its exposure the longest (94 ms). Its detections lie 0.056–0.066 px from the smooth-cover
   truth yet reproject at 0.031 px: most of that offset is common to every view, which the
   estimate takes as a slightly thinner cover. Its calibration matches the bare target's
   (hand-eye 0.022 mm, 0.0023°).
6. **The replay is a prediction, not the real images**: it finds about twice the real rings in
   most views (its renders are sharper), none in 15 views of two cameras in every cell (open:
   the detector anchors no grid there, not identified), and its station puts a table under the
   cover that the real cell did not have.
7. **The "direct" cover transport is not worth adding**: 10 % low on the paper after its exact
   n² correction, and only about five times faster.

## What to conclude about covering an E-Ink target over this table

An E-Ink target under a protective cover calibrates this rig as well as the bare target, clear or
anti-glare, 0.7 or 1.6 mm, as long as the calibration is told about the cover (`stated`) or
estimates it (`estimate`; it recovers the thickness), and no image is misassigned. Expect a few
percent fewer features with a clear cover (mostly where the table's mirror image falls), a sixth
less paper level at the automatic exposure, and, with a plain ring grid, the risk that a view whose
anchor sits on the sharp edge of the table's mirror image is anchored wrongly, which one image is
enough to wreck the calibration. A coded ring grid, which needs no anchor, showed no such failure:
under the same cover it found no wrong ring in any image and calibrated as its bare replay did. An
anti-glare finish avoids that edge, loses no features and calibrated as well as bare. Ignoring the
cover is the one setting that costs accuracy: 6 to 24 times the hand-eye angle and up to 2.7 px of
focal length.

## First measured on a wrong-mode truth

The study was first run on the six-camera rig's eye-to-hand calibration (the bench entry's mode,
wrong for this rig; G24.4). Its views were not the real ones: the real detections lie 238 px RMS
from that truth's projection at the recorded poses (17.7 px from the eye-in-hand truth's). Its
qualitative conclusions were the same: modelling the cover (stated or estimated) gave the bare
target's accuracy, ignoring it cost 0.12–0.27 mm and up to 4 px of focal length, a clear cover
cost features in the table's mirror image and anti-glare none. It differed on the failure: there
one image with 39 rings misassigned stopped the calibration at 256 samples with the sensor's
noise on, and 1 024 samples converged, which was read then as render noise; on the real geometry
the converse happened (above), and the cause is the anchor, at any sample count. The render-noise
ladder of that run (white-patch noise 10.2, 5.1, 2.6 and 1.35 % per pixel at 256, 1 024, 4 096
and 16 384 samples; detections 0.058, 0.037, 0.025 and 0.024 px on four views, none gross) is a
property of the render and stands. On that truth (labelled so; not re-measured): a 200 mm table
at the same radiance clamped the exposure at 100 ms and found fewer features under the 1.6 mm
clear cover (66.8 % against 70.3 %), the calibration unchanged; half the power (1 W) clamped the
exposure too and lost nothing; twice the power gave the same images at half the exposure.

## The "direct" cover transport: evaluated, dropped

The deferred biased option (g24_3_cover.md) was prototyped in the Blender script and not kept:
the cover stays glass for camera and glossy rays and is a Fresnel-weighted straight pass for
shadow and diffuse rays, so the print is lit by next-event estimation as if bare. Against the
caustic path at 4 096 samples it was 102 % too bright on the paper and 122 % on the ink: Cycles
scales no radiance where a camera ray enters the glass, so the 1/n² of leaving it is missing.
With that exact factor the ink agrees (−0.02 %), but the paper is still 10.2 % low: the light
the top face reflects back onto the print (total internal reflection) is a local,
pattern-dependent gain the direct path cannot carry. Ten times the 1 % bound, so it was dropped
before feature positions were compared; it was also only about five times faster (3.1 % noise at
1 024 samples against the caustic path's 3.7 % at 4 096). Nothing that renders was changed, so
G24.3 was not re-run.

## Cost

| Run | Wall time (Apple M4 Pro, Metal) |
|---|---|
| the real run (`real calibrate`), eye-in-hand | 6 min |
| a replay, 1 024 samples: bare / clear cover / anti-glare | 29 / 33–37 / 50 min |
| a replay, 256 samples, clear cover | 18 min |
| the closure replay (256 samples, no noise) | 9 min |
| another cover model on a replay's detections (`recalibrate`) | 11–45 s |
| the glare harness | under a minute |
| the seed experiment: 18 renders of 2 images, 256 to 4 096 samples | 16 min |
| the coded pair, 1 024 samples: bare / 1.6 mm clear | 35 / 41 min |

The eye-in-hand study took about five and a half hours of rendering, the wrong-mode one before it about six
and a half.

## Limits

- **One rig, one station, one board per dataset**, the six-camera tilted rig's; numbers are
  aggregates over its views and cameras.
- **The replay's images are not the real ones** in sharpness and fall-off (above): it finds about
  twice the real rings in most views and none in 15. A cell's result is a prediction for this
  geometry and light, not a copy of the real images.
- **1 024 samples is render-noise-limited** (about 5 % per pixel on a covered print, against the
  sensor's 1.1 %): detection RMS under a cover and the calibration errors that follow are upper
  bounds by about 0.013 px (the wrong-mode ladder).
- **One render per cell.** The anchor failure shows that one render can differ from the next.
- **The anti-glare lobe** is the library preset's; the ground truth refracts through a smooth
  face, so the anti-glare's detection RMS mixes the finish's real displacement with the
  detector's error.
- **The cover is in optical contact with the print** (no air gap), as the cell's cover is defined.
- **The sensor is the generic one**, not the real cameras'.
