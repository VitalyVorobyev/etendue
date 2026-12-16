# The calibration station, rendered: one light for three sensors (P27 step 3)

calib-light designed one static light for the station: a flat diffuser table around the sensor,
luminous from 90 to 350 mm from the axis, with 100 mm raised-cosine edges, 6.86 W emitted at
405 nm, in the plane of the sensor's entrance pupils, always on. This record is the rendered
check of it: etendue renders what each sensor's cameras see of an e-paper reader under its
cover (Cycles, photometric, with each camera's blur and noise), detects the ring grid in the
renders, calibrates, and compares with the truth.

Three sensors share the station, each judged inside its own working range:

| Sensor | What it is | Working range (from the pupils' plane) |
|---|---|---|
| three-camera rig | a real rig as calibrated (`etendue real station`), 494×433 px, 5 mm class lenses | none stated; rendered from 100 to 300 mm (its real captures span 155 to 198 mm) |
| six-camera, six-laser sensor | a real rig as calibrated, 720×540 px, 8 mm class lenses on tilted sensors | **75 to 175 mm** (owner's statement; its real captures span 80 to 194 mm) |
| long-range ring | `ring6_laser_long`, a **nominal design, invented** for this check ([G27.1](g27_station_rigs.md)): the same architecture, 12 mm f/8 | 175 to 275 mm, best at 250 mm |

**Assumption, stated because the ranges depend on it:** the ranges are from the sensor's
housing, and no housing front is recorded for either real rig; it is taken to be the plane of
the entrance pupils (z = 0 of the rig's frame).

The station's envelope (a cylinder of radius 150 mm from 50 to 300 mm) is what it must light;
no sensor is asked to work in all of it.

Every detection number below is **on synthetic renders**: it says how the detector does on
etendue's images, not on a camera's.

> **Correction, 2026-12-16 (evening): ring centres.** The first version of this record detected
> the renders with `etendue detect`'s default, the centres of the fitted ellipses. The real rigs'
> runs, which these renders are compared with, take calibration-rs's photometric fit
> (`center_method = "photometric"` in their manifests). Under the six-camera sensor's defocus and
> tilted sensors the ellipse centre is biased: that, not the light or the display, made the
> "+0.14 px along v" and the 0.28 px reprojection of the first version. The same renders (none
> rendered again) were detected again with `etendue detect --ringgrid-centers photometric` and
> calibrated as before. The tables below are the photometric ones; the first version's numbers
> are kept, marked as superseded. `etendue detect`'s default is unchanged (calibration-rs's, and
> the gate records rest on it): a render meant to be set beside a real run is detected with the
> real run's centre method.

## Result: one station, three sensors

The same table, all on, nothing switched; per sensor only the exposure differs. Target frames,
representative pose sets (15 to 19 poses over the sensor's range, level and tilted to 24°), a
clear cover. Photometric ring centres, as the real runs.

| | three-camera rig | six-camera sensor, 75–175 mm | long-range ring, 175–275 mm |
|---|---|---|---|
| target shown | 16×10 at 7.984 mm (as captured) | 33×19 at 3.992 mm, coded (as captured) | 33×19 at 3.992 mm, coded |
| exposure, target frame | 20.6 ms, gain 1, f/4 | 20 ms, gain 1, f/4 | 80 ms, gain 1, f/8 |
| views (camera images) | 57 | 90 | 90 |
| markers found, of those whole in the image | 96.5 % | 80.4 % | 97.9 % |
| views with under 80 % of their whole markers | 0 of 48 | 25 of 90 | 0 of 90 |
| centre error: bias (u, v), σ, P95 | (0.00, 0.00), 0.07, 0.19 px | (0.00, 0.00), 0.08, 0.21 px | (0.00, 0.00), 0.04, 0.11 px |
| white / black level, of 255 | 115 / 29 | 80 / 21 | 113 / 34 |
| saturated pixels, worst image | 5.3 % | 0.6 % | 0.0 % |
| calibration: mean reprojection (rms per axis) | 0.031 px (0.025) | 0.062 px (0.052) | 0.049 px (0.041) |
| focal lengths, worst camera | 7.0e-4 | 5.2e-4 | 1.0e-4 |
| principal point, worst camera | 0.12 px | 0.30 px | 0.22 px |
| rig extrinsics, worst camera | 0.011° / 0.05 mm | 0.023° / 0.09 mm | 0.008° / 0.05 mm |
| hand-eye | 0.008° / 0.20 mm | 0.010° / 0.07 mm | 0.002° / 0.05 mm |
| laser planes, worst camera (median): normal, distance | | 0.014° (0.009°), 0.04 mm (0.03 mm) ¹ | 0.14° (0.01°), 0.44 mm (0.01 mm) ¹ |

¹ The representative sets have no laser frames; the six-camera row is the real run's 20 poses
with laser frames, the long-range row its range set (below). Conditional on the scatter model
(below).

- **Photometric centres remove the bias and most of the error.** The centre error falls from
  0.12 / 0.31 / 0.15 px σ to 0.07 / 0.08 / 0.04 px, its bias to under 0.01 px on every sensor,
  and the calibrations' reprojection by 2.7 to 4.5 times; the rig, hand-eye and focal errors
  fall with it.
- **They find fewer of the six-camera sensor's small markers**: 80.4 % against 85.5 %. At 75 mm
  the photometric fit finds more (94 % against 89 %), at 175 mm, where the pitch is 30 px, far
  fewer (70 % against 86 %; 16 of 18 views under 80 %). The real runs detect the same way.
- **The station serves all three, static and all on.** No sensor needs a change of the light's
  geometry, a sector pattern or a second shot. Every pose of every sensor was used by the
  calibration.
- **The six-camera sensor decides, and its limit is its own optics, not the light.** Its losses
  are markers out of focus and markers too small in the image (below), with the same table and
  the same reader that give the long-range ring 98 %. The long-range ring sees the table's
  mirror image over about half of every frame and loses nothing to it.
- The calibrations are of one noise realisation each; differences between columns of a few
  hundredths of a pixel or of a millimetre are not resolved.

Superseded (first version, ellipse centres, the same renders):

| | three-camera rig | six-camera sensor, 75–175 mm | long-range ring, 175–275 mm |
|---|---|---|---|
| target shown | 16×10 at 7.984 mm (as captured) | 33×19 at 3.992 mm, coded (as captured) | 33×19 at 3.992 mm, coded |
| exposure, target frame | 20.6 ms, gain 1, f/4 | 20 ms, gain 1, f/4 | 80 ms, gain 1, f/8 |
| views (camera images) | 57 | 90 | 90 |
| markers found, of those whole in the image | 96.4 % | 85.5 % | 97.2 % |
| views with under 80 % of their whole markers | 0 of 48 | 14 of 90 | 0 of 90 |
| centre error: bias (u, v), σ, P95 | (−0.03, +0.02), 0.12, 0.33 px | (+0.01, +0.14), 0.31, 1.02 px | (0.00, +0.04), 0.15, 0.42 px |
| white / black level, of 255 | 115 / 29 | 80 / 21 | 113 / 34 |
| saturated pixels, worst image | 5.3 % | 0.6 % | 0.0 % |
| calibration: mean reprojection | 0.084 px | 0.278 px | 0.139 px |
| focal lengths, worst camera | 7.0e-4 | 8.2e-4 | 9.5e-4 |
| principal point, worst camera | 1.1 px | 1.7 px | 2.0 px |
| rig extrinsics, worst camera | 0.10° / 0.07 mm | 0.09° / 0.15 mm | 0.08° / 0.27 mm |
| hand-eye | 0.03° / 0.33 mm | 0.03° / 0.30 mm | 0.03° / 0.16 mm |

## The set-up

- **The light**: calib-light's station document, imported by `etendue station import`
  (annulus 90 to 350 mm, `edge_taper` 100 mm at both edges, 6.856 W, in the pupils' plane,
  emitting upwards; [G27.2](g27_2_soft_table.md) checks the tapered annulus). Radiance of the
  untapered part 9.87 W/(m²·sr).
- **The sensor model** is calib-light's, not a measurement of these cameras: an IMX287 template
  (6.9 µm, full well 33 000 e⁻, read noise 3.1 e⁻, QE 0.52 at 405 nm, 0.124 DN/e⁻ at 12 bits),
  lens transmission 0.852, f/4. The import's report says which are from a data sheet and which
  assumed (dark current, conversion gain, transmission, f-number). The renders read out 8 bits
  (black level 2 DN), as the real images are.
- **Blur**: each camera's own (`blur` in the photometric document). The six-camera rig keeps the
  optics its replay was built with (f/3.1, focused at 0.14 m, sensors tilted about −5°) for the
  blur, while its levels are for the design's f/4. The three-camera rig: f/4, focused at 0.18 m.
  The long-range ring: its design (f/8, each camera focused on its laser's plane).
- **The target**: the InkPad Lite's ring grids as captured, drawn on the display's pixels
  (`display`: 825×1200 px at 0.169 mm, one bit, a pixel is ink when its centre is). White 0.20
  and black 0.025 under a clear cover of index 1.52, **1.55 mm** thick (the cover as measured on
  the real laser frames, pooled 1.546 ± 0.014 mm; one slab is an adequate model of it). The
  anti-glare variant scatters the cover's reflection over a 20° lobe.
- **Poses**: the pose generator's (`etendue scenario sphere`), reachable by the FR5 holding the
  reader above the upward-looking sensor, every camera seeing at least 5 % of the pattern.
- **Renders**: Blender 5.2.2, Cycles on the GPU (Metal, Apple M4 Pro), 256 samples per pixel, at
  each rig's true resolution, `etendue render --photometric … --samples 256 --ambient 0`.
  A 720×540 target frame takes 5 to 8 s, with its laser frame and the laser's depth view 14 s; a
  494×433 frame 3.5 s.
- **Detection and calibration**: `etendue detect --ringgrid-centers photometric` (the real runs'
  centre method; the first version used the default, ellipse centres), then
  `etendue calibrate --cover-model auto` with the procedure of the rig (`rig_handeye`, and
  `rig_handeye_laserline` where lasers are rendered). `detect` has no distortion-aware pass;
  none was run.

"Whole markers" are those whose outer ring is entirely inside the image; a view is counted as
lost when it has at least 20 of them and under 80 % are found.

## Levels against calib-light's predictions

calib-light predicts the electrons at named points of the target at six named poses per rig
(white under the cover, and the cover's specular share). The same poses rendered with a blank
white display, noise-free, sharp, at 12 bits, f/4:

| | probes | rendered / predicted, median | range |
|---|---|---|---|
| all | 115 | 0.984 | 0.68 to 1.19 |
| six-camera rig, no glare (specular under 2 %) | 34 | 0.961 | 0.92 to 1.07 |
| six-camera rig, glare 2 to 50 % | 18 | 1.031 | 0.93 to 1.09 |
| six-camera rig, glare over 50 % | 30 | 0.953 | 0.93 to 1.04 |
| three-camera rig, no glare | 16 | 1.015 | 0.94 to 1.09 |
| three-camera rig, glare 2 to 50 % | 9 | 1.065 | 0.68 to 1.19 |
| three-camera rig, glare over 50 % | 8 | 1.039 | 1.01 to 1.11 |

- The medians are within 2 to 6 % of the predictions; single probes are within 9 % except at the
  edge of the mirror image, where a probe a few millimetres off flips between glare and none
  (the 0.68 and 1.19).
- Likely causes of what is left, none tuned: the cover's index (1.52 here, 1.5 there: 6 % more
  reflection), the working f-number (etendue's is 4.11 to 4.24 at these focus distances where
  calib-light takes 4.0: −5 to −11 %, partly hidden by the first), vignetting (cos⁴ here).
- These level renders used the 1.5 mm cover; the thickness does not enter the levels.

## The six-camera sensor in its range

Target frames, clear cover, soft table, 33×19 at 3.992 mm.

| Distance | 75 mm | 100 mm | 125 mm | 150 mm | 175 mm |
|---|---|---|---|---|---|
| whole markers found | 94 % | 79 % | 95 % | 82 % | 70 % |
| centre error, rms per axis | 0.18 px | 0.10 px | 0.07 px | 0.06 px | 0.06 px |
| *superseded (ellipse centres)*: found, centre error | 89 %, 0.45 px | 77 %, 0.29 px | 94 %, 0.22 px | 83 %, 0.34 px | 86 %, 0.34 px |

| Tilt | 0° | 10° | 24° |
|---|---|---|---|
| whole markers found | 86 % | 80 % | 75 % |
| centre error, rms per axis | 0.08 px | 0.08 px | 0.07 px |
| *superseded (ellipse centres)*: found, centre error | 91 %, 0.36 px | 88 %, 0.31 px | 76 %, 0.29 px |

What a lost marker has in common (all 12 587 whole markers of the set; ellipse centres, superseded,
in brackets):

| Marker pitch in the image | under 25 px | 25–35 px | 35–50 px | 50–70 px | over 70 px |
|---|---|---|---|---|---|
| found | 0 % (2 %) | 49 % (70 %) | 89 % (92 %) | 92 % (91 %) | 91 % (87 %) |

| Michelson contrast of the marker | under 0.15 | 0.15–0.25 | 0.25–0.4 | 0.4–0.6 | over 0.6 |
|---|---|---|---|---|---|
| found | 35 % (66 %) | 72 % (74 %) | 75 % (81 %) | 92 % (90 %) | 91 % (94 %) |

- **Where it degrades**: at 175 mm, where the pitch falls to 30 px (the photometric fit keeps
  half of the markers under 35 px, the ellipse fit kept 70 %), and at 24° of tilt (the far side
  of the target is small and out of focus: at 100 mm and 24° two of the six cameras find under a
  third of their markers). The centre error is largest at 75 mm, where a marker is 64 px across
  and blurred; there a bias of −0.06 px along v is left, under 0.02 px from 100 mm on.
- *Superseded:* the first version found **a centre bias of +0.14 px along the image's v**, common
  to all six cameras and growing with the marker's size in the image (+0.10 px with a 3.38 mm
  pitch, +0.21 px with 5.75 mm), and read it as the tilted sensors' asymmetric blur. It was the
  ellipse centre's: with photometric centres the bias is (0.00, 0.00) px over the set and
  under 0.01 px at every pitch of the target sweep (3.38 to 5.75 mm; ellipse: +0.10 to
  +0.21 px).
- **The mirror image of the table** is in these frames: a level target shows the table's dark
  centre as a 45 mm disc around the point halfway between the axis and the camera, whatever the
  distance, and the table around it. At 75 mm the whole field is inside the dark disc; at 175 mm
  its corners are outside; tilted, a bright band crosses the frame. It lowers the contrast (a
  quarter of the markers are under 0.25) and costs some markers, but less than focus and size
  do: with the anti-glare cover the yield is the same (below).
- **Beyond the range** (rendered before the range was stated and detected with ellipse centres,
  one line for the record, not detected again): with the same optics the yield falls to 70 % at
  200 mm, 58 % at 250 mm and 40 % at 300 mm, as the blur circle grows to about 10 px against a
  pitch of 24 px. That is why the range ends where it does.

The whole range (47 poses, 282 views: every distance level and at 10°, 20° and 24°, and level
25 and 50 mm off the axis), with laser frames:

| | whole markers found | lost views | centre bias, σ, P95 | reprojection | focal, principal point | rig extrinsics | hand-eye |
|---|---|---|---|---|---|---|---|
| range, 47 poses | 79.7 % | 81/282 | (0.00, 0.00), 0.08, 0.21 px | 0.062 px | 5.1e-4, 0.21 px | 0.01° / 0.09 mm | 0.005° / 0.10 mm |
| the real run's 20 poses (80 to 194 mm) | 77.7 % | 38/120 | (0.00, 0.00), 0.07, 0.18 px | 0.059 px | 4.2e-4, 0.33 px | 0.02° / 0.09 mm | 0.006° / 0.13 mm |
| *superseded (ellipse)*: range | 83.8 % | 57/282 | (0.00, +0.13), 0.30, 1.00 px | 0.277 px | 6.5e-4, 0.98 px | 0.08° / 0.21 mm | 0.03° / 0.33 mm |
| *superseded (ellipse)*: real run's poses | 83.8 % | 25/120 | (+0.01, +0.14), 0.29, 0.94 px | 0.262 px | 1.0e-3, 1.68 px | 0.09° / 0.26 mm | 0.02° / 0.22 mm |

By distance, 75 to 175 mm: 80, 87, 94, 84, 69 % found (ellipse: 74, 84, 93, 85, 80). By tilt,
0° to 24°: 83, 85, 77, 73 % (ellipse: 90, 89, 80, 74). Off the axis by 25 and 50 mm: 80 and 84 %
(ellipse: 89 and 91).

**Usable lateral extent** (the generator's kept poses, level, every camera seeing at least 5 %
of the pattern; x is across the reader's short side): ±25 mm at every distance; ±50 mm at every
distance along y and at four of the five along x; ±75 mm at four (y) and three (x) of the five;
±100 mm only along y, at three; nothing at ±100 mm along x. The field of this sensor is 47 to
110 mm wide over its range, so the station's 150 mm radius is not this sensor's to use.

### Laser frames

Laser frames are sequential: each camera is exposed with its own laser only, for 90 µs at
gain 4, with the table left on (`laser_frame` in the photometric document). Before this work
etendue's renders already put only the paired laser in a camera's laser image (`LaserSpec::camera`,
`render::imaged_by`; a laser that names no camera is imaged by all); a test now holds it. What
was missing was the laser frame's own exposure: the scene's light was dimmed by a fixed factor.

| | background, above black | stripe peak, median (10th to 90th percentile) | columns saturated |
|---|---|---|---|
| the real run's poses, 120 frames | 2.0 DN of 255 | 74 DN (34 to 127) | 0 of 86 382 |
| the range, 282 frames | 1.9 DN | 89 DN (36 to 118) | 1 of 199 928 |
| real laser frames (42 camera images) | 0 DN | 72 DN (43 to 130) | |

- **The frame is dark with the table on**: the table adds 2 DN of 255 where the target is lit
  (90 µs × 4 against 20 ms × 1 is 1.8 % of the target frame's level; calib-light predicts about
  1.4 DN), under the 99th percentile of the noise (6 DN). The real frames, with their own
  light, read 0.

| laser planes against the truth | normal, worst camera (median) | distance, worst | points triangulated on the plane, rms, worst (median) | stripe pixels |
|---|---|---|---|---|
| the real run's poses | 0.014° (0.009°) | 0.04 mm | 0.02 mm (0.02 mm) | 45 979 |
| the range, 47 poses | 0.30° (0.01°) | 0.16 mm | 0.93 mm (0.03 mm) | 107 088 |
| *superseded (ellipse)*: the real run's poses | 0.06° (0.04°) | 0.08 mm | 0.03 mm (0.03 mm) | 45 979 |
| *superseded (ellipse)*: the range | 0.29° (0.06°) | 0.13 mm | 0.91 mm (0.05 mm) | 107 088 |

Over the range one camera's plane is off by 0.30° and its triangulated points by 0.9 mm rms
(a second by 0.30 mm), with either centre method: it is that camera's stripes, not its target
features. The other four are within 0.02° and 0.04 mm (ellipse: 0.07° and 0.05 mm).

- **The laser's power is not known.** At the 2 mW the scenes had, the stripe was 1 to 6 DN: not
  detectable. 40 mW puts its peak where the real frames have it, and is what these renders use.
- **Conditional on the scatter model.** These renders scatter the stripe on the cover's top face
  (what is now `laser_scatter = cover_top`). The study of the real laser frames finds it
  scatters at the ink layer under the clear cover. The plane errors below are therefore of a
  self-consistent simulation, not a prediction for the real reader. The ink-layer model came
  after this record ([laser_under_cover.md](laser_under_cover.md)), which has the same cell's
  laser frames under it.

## The three-camera rig

Target frames, clear cover, soft table, the 16×10 grid at 7.984 mm.

| | whole markers found | lost views | centre bias, σ, P95 | reprojection | focal, principal point | rig extrinsics | hand-eye |
|---|---|---|---|---|---|---|---|
| representative, 19 poses | 96.5 % | 0/48 | (0.00, 0.00), 0.07, 0.19 px | 0.031 px | 7.0e-4, 0.12 px | 0.01° / 0.05 mm | 0.008° / 0.20 mm |
| 100 to 300 mm, 57 poses | 96.6 % | 2/142 | (0.00, 0.00), 0.07, 0.18 px | 0.032 px | 7.2e-4, 0.12 px | 0.006° / 0.05 mm | 0.009° / 0.20 mm |
| the real run's 8 poses (155 to 198 mm) | 97.9 % | 0/23 | (0.00, 0.00), 0.06, 0.15 px | 0.026 px | 1.0e-3, 0.51 px | 0.02° / 0.08 mm | 0.018° / 0.23 mm |
| *superseded (ellipse)*: representative | 96.4 % | 0/48 | (−0.03, +0.02), 0.12, 0.33 px | 0.084 px | 7.0e-4, 1.11 px | 0.10° / 0.07 mm | 0.03° / 0.33 mm |
| *superseded (ellipse)*: 100 to 300 mm | 96.1 % | 3/142 | (−0.03, +0.02), 0.12, 0.31 px | 0.084 px | 6.5e-4, 0.45 px | 0.03° / 0.06 mm | 0.04° / 0.22 mm |
| *superseded (ellipse)*: real run's poses | 97.8 % | 0/23 | (−0.03, +0.05), 0.12, 0.27 px | 0.083 px | 9.4e-4, 1.96 px | 0.17° / 0.33 mm | 0.13° / 0.29 mm |

By distance, 100 to 300 mm in steps of 50: 87, 97, 98, 97, 96 % found, with a centre error of
0.21, 0.09, 0.05, 0.04, 0.04 px rms per axis (ellipse: 0.32, 0.15, 0.11, 0.09, 0.08). By tilt,
0°, 12°, 24°: 97, 97, 96 %. Off the axis by 50, 100 and 150 mm: 98, 98 and 85 %.

- **What its focus supports: 150 to 300 mm.** At 100 mm the markers are 89 px across and blurred:
  they are found less often and located four times worse. Nothing is lost at the far end.
- The brightest images saturate (up to 19 % of the pixels of one view, in the mirror image of
  the table, level at 150 mm and 50 mm off the axis); the exposure is calib-light's, for the brightest view's
  white at about half of full scale, not tuned.
- Eight poses, as the real run has, calibrate the rig visibly worse than 19 or 57 (principal
  point 0.5 px, rig 0.08 mm; ellipse: 2 px, 0.33 mm). The hand-eye translation (0.2 mm) is the
  same with 8, 19 or 57 poses.

## The long-range ring

`ring6_laser_long` is invented: six 12 mm f/8 cameras on a 103.6 mm ring, axes meeting at
250 mm, each focused on its own laser's plane, lasers of 40 mW (a choice). Its exposure is the
short sensor's times four, for f/8: 80 ms for the target frame, 360 µs at gain 4 for the laser
frame, so the table's level in both is what the short sensor has.

| | whole markers found | lost views | centre bias, σ, P95 | reprojection | focal, principal point | rig extrinsics | hand-eye |
|---|---|---|---|---|---|---|---|
| representative, 15 poses | 97.9 % | 0/90 | (0.00, 0.00), 0.04, 0.11 px | 0.049 px | 1.0e-4, 0.22 px | 0.008° / 0.05 mm | 0.002° / 0.05 mm |
| range, 37 poses, with laser frames | 97.6 % | 0/222 | (0.00, 0.00), 0.04, 0.11 px | 0.049 px | 1.1e-4, 0.20 px | 0.008° / 0.04 mm | 0.002° / 0.05 mm |
| *superseded (ellipse)*: representative | 97.2 % | 0/90 | (0.00, +0.04), 0.15, 0.42 px | 0.139 px | 9.5e-4, 1.97 px | 0.08° / 0.27 mm | 0.03° / 0.16 mm |
| *superseded (ellipse)*: range | 96.8 % | 0/222 | (0.00, +0.04), 0.15, 0.42 px | 0.140 px | 1.0e-3, 2.36 px | 0.09° / 0.37 mm | 0.02° / 0.11 mm |

By distance, 175 to 275 mm: 99, 98, 98, 97, 97 % found. By tilt, 0°, 10°, 24°: 98, 98, 96 %.
Off the axis by 25 and 50 mm: 98 and 99 %. Usable lateral extent, as for the short sensor: ±25 mm at
every distance; ±50 mm at every distance along y, four of five along x; ±75 mm at every
distance along y, three along x; ±100 mm at four along y, none along x.

Laser frames (360 µs, gain 4, table on, each camera with its own laser): background 2.4 DN
above black, stripe peak 75 DN median (55 to 90), 430 of 157 667 stripe columns saturated.
Laser planes against the truth: normal 0.14° worst camera (median 0.01°), distance 0.44 mm
worst (median 0.01 mm), triangulated points 0.58 mm rms worst (median 0.06 mm), from 19 096
stripe pixels (86 per frame, against 380 for the short sensor: the stripe extraction keeps far
fewer of this sensor's pixels, not looked into). Conditional on the scatter model, as above.
Ellipse centres (superseded): normal 0.14° (0.04°), distance 0.48 mm (0.04 mm), triangulated
0.56 mm (0.09 mm); the worst camera is the same and as bad with either.

- **The station calibrates it**, in the whole of its range, with nothing lost. With ellipse
  centres its principal point was the least well determined of the three (2 px); with the
  photometric ones it is 0.2 px, as well as the others'.

- **The mirror image of the table veils about half of every frame** of this sensor: its cameras
  are 104 mm from the axis, so the dark disc on a level target is centred 52 mm off the axis and
  the field (108 × 86 mm at 250 mm) reaches well outside it. a quarter of its markers have a contrast
  between 0.15 and 0.25, and 98 % of those are found: with a sharp image and a pitch of 35 px or
  more the detector does not need the contrast.
- **Its pupils are over the table's inner ramp** (the table starts at 90 mm). The ramp's radiance
  there is under 5 % of the table's, and a housing over it would shade little; the renders have
  no housing.

## Soft against hard edges, clear against anti-glare

The same poses, the table with and without its ramps (same radii, same emitted power), the
cover clear and anti-glare.

| | whole markers found | lost views | centre σ | white / black | reprojection | hand-eye |
|---|---|---|---|---|---|---|
| six-camera: soft, clear | 80.4 % (85.5 %) | 25/90 (14/90) | 0.08 px (0.31) | 80 / 21 | 0.062 px (0.278) | 0.010° / 0.07 mm (0.03° / 0.30 mm) |
| six-camera: hard, clear | 77.6 % (85.1 %) | 29/90 (17/90) | 0.10 px (0.28) | 132 / 32 | 0.065 px (0.262) | 0.015° / 0.22 mm (0.05° / 0.41 mm) |
| six-camera: soft, anti-glare | 79.8 % (86.5 %) | 27/90 (14/90) | 0.11 px (0.32) | 96 / 45 | 0.069 px (0.285) | 0.015° / 0.08 mm (0.07° / 0.72 mm) |
| three-camera: soft, clear | 96.5 % (96.4 %) | 0/48 | 0.07 px (0.12) | 115 / 29 | 0.031 px (0.084) | 0.008° / 0.20 mm (0.03° / 0.33 mm) |
| three-camera: hard, clear | 92.0 % (96.6 %) | 0/48 | 0.07 px (0.12) | 156 / 82 | 0.037 px (0.083) | 0.014° / 0.18 mm (0.08° / 0.15 mm) |
| long-range: soft, clear | 97.9 % (97.2 %) | 0/90 | 0.04 px (0.15) | 113 / 34 | 0.049 px (0.139) | 0.002° / 0.05 mm (0.03° / 0.16 mm) |
| long-range: soft, anti-glare ² | (97.4 %) | (0/90) | (0.17 px) | 137 / 60 | (0.156 px) | (0.05° / 0.41 mm) |

Photometric centres; the superseded ellipse values in brackets. ² Not detected again: this cell
was rendered again since, for other work, so only its first-version (ellipse) numbers exist for
these renders.

- **Soft against hard: with the real runs' centres, the soft table finds more markers.** The
  hard-edged table of the same power is brighter in the image and its mirror image is stronger
  (the three-camera rig's black level goes from 29 to 82 DN). With ellipse centres the detector
  found as many markers under either; the photometric fit, which models the marker's image, finds
  3 to 5 points fewer under the hard table (the three-camera rig loses them at 250 and 300 mm,
  where the mirror image fills the frame), and its hand-eye is no better. This is in line with
  calib-light's choice of ramps; one realisation per cell, so it is a tendency, not a
  measurement of their worth.
- **Anti-glare: no gain.** It spreads the mirror image into a veil over the whole frame: the
  black level rises, the yield stays, the centre error and the calibration are slightly worse,
  and with photometric centres a v bias of +0.06 px returns on the six-camera sensor. A clear
  cover is the better one for this station.

## Which target

Calibration error on the representative set, the patterns that fit the display's 139 × 203 mm,
photometric centres (the first version's ellipse rows kept as superseded). The alternatives have a pitch of a whole number of display pixels and the real grids'
proportions.

| three-camera rig | whole markers found | lost views | centre σ | principal point | rig extrinsics | hand-eye |
|---|---|---|---|---|---|---|
| 16×10 at 7.984 mm (real) | 96.5 % | 0/48 | 0.07 px | 0.12 px | 0.011° / 0.05 mm | 0.008° / 0.20 mm |
| 19×11 at 6.591 mm | 97.0 % | 0/57 | 0.05 px | 0.21 px | 0.032° / 0.04 mm | 0.014° / 0.22 mm |
| 25×15 at 5.323 mm (real) | 96.7 % | 0/57 | 0.05 px | 0.13 px | 0.012° / 0.03 mm | 0.003° / 0.12 mm |
| 27×17 at 4.732 mm | 96.3 % | 0/57 | 0.05 px | 0.26 px | 0.030° / 0.04 mm | 0.009° / 0.07 mm |
| 33×19 at 3.992 mm | 94.3 % | 0/57 | 0.05 px | 0.16 px | 0.016° / 0.02 mm | 0.004° / 0.04 mm |
| *superseded (ellipse)*: 16×10 | 96.4 % | 0/48 | 0.12 px | 1.11 px | 0.10° / 0.07 mm | 0.03° / 0.33 mm |
| *superseded (ellipse)*: 19×11 | 96.2 % | 0/57 | 0.10 px | 0.50 px | 0.05° / 0.02 mm | 0.03° / 0.16 mm |
| *superseded (ellipse)*: 25×15 | 92.7 % | 1/57 | 0.09 px | 0.37 px | 0.04° / 0.03 mm | 0.03° / 0.10 mm |
| *superseded (ellipse)*: 27×17 | 87.5 % | 8/57 | 0.09 px | 0.72 px | 0.07° / 0.03 mm | 0.03° / 0.06 mm |
| *superseded (ellipse)*: 33×19 | 74.6 % | 24/57 | 0.09 px | 0.52 px | 0.05° / 0.06 mm | 0.05° / 0.14 mm |

| six-camera sensor | whole markers found | lost views | centre σ | principal point | rig extrinsics | hand-eye |
|---|---|---|---|---|---|---|
| 39×23 at 3.380 mm | 74.3 % | 31/90 | 0.09 px | 0.32 px | 0.023° / 0.09 mm | 0.012° / 0.15 mm |
| 33×19 at 3.992 mm (real) | 80.4 % | 25/90 | 0.08 px | 0.30 px | 0.023° / 0.09 mm | 0.010° / 0.07 mm |
| 27×17 at 4.732 mm | 85.6 % | 16/90 | 0.10 px | 0.70 px | 0.057° / 0.15 mm | 0.015° / 0.28 mm |
| 23×13 at 5.746 mm | 89.5 % | 11/72 | 0.12 px | 0.74 px | 0.063° / 0.19 mm | 0.026° / 0.38 mm |
| *superseded (ellipse)*: 39×23 | 76.9 % | 30/90 | 0.27 px | 1.75 px | 0.12° / 0.23 mm | 0.03° / 0.25 mm |
| *superseded (ellipse)*: 33×19 | 85.5 % | 14/90 | 0.31 px | 1.73 px | 0.09° / 0.15 mm | 0.03° / 0.30 mm |
| *superseded (ellipse)*: 27×17 | 87.8 % | 11/90 | 0.35 px | 1.50 px | 0.19° / 0.31 mm | 0.13° / 1.05 mm |
| *superseded (ellipse)*: 23×13 | 87.3 % | 10/72 | 0.36 px | 2.60 px | 0.24° / 0.38 mm | 0.18° / 1.22 mm |

- **Three-camera rig: the 25×15 grid of the real pair, or a finer one.** With photometric
  centres the far views are no longer lost under 5.3 mm (at 300 mm: 25×15 97 %, 33×19 92 %;
  ellipse: 88 % and 56 %), smaller markers are located better (at 100 mm 0.21 px with the 16×10
  grid, 0.10 px with 25×15, 0.07 px with 33×19), and the finer grids give the better hand-eye
  (0.20 mm with 16×10, 0.12 mm with 25×15, 0.04 mm with 33×19). The 33×19 grid is the six-camera
  sensor's, so one grid could serve all three sensors; one realisation per grid, so the ranking
  among the fine grids is not resolved. *Superseded:* "or 19×11 at 6.59 mm if it must work to
  300 mm", which was the ellipse centres' loss of small far markers.
- **Six-camera sensor: the real 33×19 at 3.992 mm.** A finer grid loses the 175 mm views; a
  coarser one finds more markers but locates them worse and calibrates worse (principal point
  0.7 px, hand-eye 0.3 to 0.4 mm, against 0.3 px and 0.07 mm).
- **Long-range ring: the same 33×19 grid** (its pitch in the image is 30 to 60 px over the range).
- A pitch on the display's pixel grid did not show an advantage of its own.

## The twin check against real images

Three views of the real six-camera run (18 camera images) against the renders of the same
poses (`station_rig6_real_poses`). Only what does not depend on the light's level is compared:
the real cell had its own light and an automatic exposure.

| | real | rendered |
|---|---|---|
| white / black level at the markers, median | 100 / 38 DN | 86 / 28 DN |
| white over black, median | 2.59 | 2.88 |
| width of a ring's outer edge (step over steepest slope), median | 4.7 px | 4.3 px |
| the same, 10th to 90th percentile | 2.8 to 6.9 px | 2.6 to 6.8 px |
| markers found | 1874 | 2159 (of 2575 whole) |

The levels are measured at the markers each side found, so the rendered ones moved a little with
the photometric centres (first version: 86 / 31 DN, 2.65, 2210 found).

- Contrast and blur of the renders are the real images' to within about 10 %; the render finds
  1.1 times the markers per image.
- **Reprojection: the renders are now easier than the real images, not harder.** The real
  six-camera runs (20 and 19 poses, the coded and the plain grid, photometric centres, the cover
  and a blur shift) have 0.119 and 0.085 px rms per axis; the rendered calibration of the coded
  run's 20 poses has 0.049 px (0.059 px mean). The real three-camera runs (8 poses each, the
  cover, p1 and p2 free) have 0.039 and 0.037 px; their rendered twin 0.021 px.
- *Superseded:* the first version read 0.26 px (mean) for the rendered six-camera poses as "the
  renders are harder on the detector than the real images, by about a factor of two, cause not
  identified", with the display's one-bit pixels as a candidate. The cause was the ellipse
  centres; the one-bit display is not needed to explain anything.
- **What the simulation lacks.** A private study of the real six-camera captures (held-out
  residuals, aggregates only) finds that the rendered residuals are white (their nearest-
  neighbour nugget is the whole error, with no camera-fixed field) while two thirds of the real
  residual variance is structured. The renders reproduce the real noise floor (about 0.07 px
  against 0.06 to 0.09 px, 2-D) and none of the structure, because the simulated camera has a
  central lens with a symmetric blur and the simulated display is flat and exact. Missing:
  - **pupil walk**: the real lenses are not central; a projection centre moving along the lens
    axis by about −6 mm·tan²θ fits both captures, every camera and every fold;
  - **PSF asymmetry**: the real centres move with the blur gradient 2 to 4 times as much as a
    Gaussian PSF predicts, and the blur shift depends on the target;
  - **the display's imperfection**: a bow of about 0.1 mm over the display and per-marker
    errors of about 10 µm.

  Until these are simulated, the twin predicts the noise floor of a calibration, not its
  structured error; the six-camera sensor's calibration numbers in this record are therefore on
  the optimistic side for the real sensor.

## If static light failed: sectors

It does not fail for any of the three sensors, so nothing was built. For the record:

- The hardware may be wired as 16 switchable sectors. The mirror geometry says which would
  matter: a camera at C sees, at the target point P of a level target, the table point 2P − C.
  For the long-range ring's field that is the part of the table opposite the camera, out to
  about 230 mm from the axis: a quarter to a third of the sectors, different for every camera.
  A fixed pattern cannot serve six cameras around the axis; switching per camera (as the lasers
  are) could. Tilting the target by 24° moves the mirror image by about 280 mm at 250 mm, so no
  larger dark centre avoids it either.
- etendue cannot simulate it yet: sector weights exist on `IndirectAnnular` only, not on
  `Annulus`, and the two-shot merge is parked.

## Not done

- No distortion-aware detection pass.
- The laser model under the cover (scatter at the ink layer) is unchanged.
- The hard-edged table with the anti-glare cover was not rendered.
- The long-range ring's anti-glare cell was not detected again with photometric centres (its
  renders were replaced since by other work); the renders beyond the six-camera sensor's range
  were not either.
- The simulation has no pupil walk, no asymmetric blur and an exact, flat display (the twin
  check above).
- The sensor numbers are calib-light's template, not measurements.

## When and where

- Measured 2026-12-16 on an Apple M4 Pro, Blender 5.2.2, calibration-rs 1.4.0.
- etendue commit `b2f0a44` (branch `station/record`: `fac88f0` of main with `ring6_laser_long`).
  The first renders of the six-camera rig (to 300 mm, 2 mW lasers, a 1.5 mm cover) were
  discarded for the ones here; the release binary is `fac88f0`'s.
- Corrected 2026-12-16 (ring centres): the same renders detected again with
  `--ringgrid-centers photometric` and calibrated again, release binary of etendue `5eeb267`,
  calibration-rs 1.4.0. The first version's numbers are kept above as superseded.
- The rigs as calibrated, the reader's patterns and the real images are private: the cells are
  built and rendered locally (`local/projects/`), and only aggregates are here.

```bash
etendue station import <calib-light station.json> -o <dir>      # lights.json, photometric_<rig>.json, levels.json
etendue gt <cell>/scene.json <cell>/scenario.json -o <dataset>
etendue render <cell>/scene.json <cell>/scenario.json -o <dataset> \
    --photometric photometric_<rig>.json --samples 256 --ambient 0
etendue detect <dataset> --ringgrid-centers photometric
etendue calibrate <dataset> --features <dataset>/features.json \
    --procedure <rig_handeye | rig_handeye_laserline procedure> --cover-model auto -o <dataset>/calibration.json
```
