# Replaying a real calibration

A real calibration tells you what your cell is: each camera's model and pose on the rig, the
hand-eye, where the target was. `etendue real replay` rebuilds that cell as a scene, lights it
with a light table you choose, renders every view the robot took, and calibrates the images the
way the real ones were. Because the replay's truth is the real calibration, every number it
estimates can be checked.

Use it to answer questions such as:
- Does my pipeline recover a cell exactly when the images are ideal (the **closure**)?
- What does a different light, surface or cover do to my detections and my calibration?
- Is a target under glass still usable over this light, and with which calibration settings?

## Running it

First calibrate the real data and keep the run ([`real calibrate`](cli.md#real-calibrate)):

```bash
etendue real calibrate my_rig --config my_rig_config.toml --device-spec my_rig_spec.json -o runs/real
```

Then replay it in a cell:

```bash
etendue real replay runs/real --cell examples/cell_table.json -o runs/replay
```

- `--samples N` sets the render's samples per pixel (the cell's `render.samples` by default).
- `--cover-model none | stated | estimate` sets how the replay's calibration treats a cover
  (below).
- `--robot-poses recorded | corrected` poses the views by the robot's recorded poses (the
  default) or as the calibration corrected them ([below](#robot-poses)).
- `--cpu` renders on the CPU.

The images of the real dataset must still be where `real calibrate` found them: the replay takes
its views from the run's detections. Rendering needs Blender ([Installation](installation.md)).
A replay renders every view of every camera, so it takes minutes: a 19-view, six-camera rig at
256 samples per pixel renders in about 8 minutes on an Apple M4 Pro under a clear cover, and the
calibration takes several minutes more. Under a cover, use at least 1 024 samples (about 35
minutes for that rig, 50 with an anti-glare cover): see [Samples under a
cover](#samples-under-a-cover).

## What it builds

- **The truth** is the real calibration: each camera's calibrated model, its pose on the rig,
  the hand-eye and the target's pose, and the robot poses of the views the calibration used.
- **The target** is the board of the real dataset, drawn where the calibration put it. A cell
  may draw another board at the same place.
- **The light** is an annular light table and, if you want, a uniform white surround. With
  `"placement": "auto"` the table lies under the cameras with its hole on their mean axis, so
  they look up through the hole at the target. A rig on the robot (eye-in-hand) carries the table
  with it, fixed at the same station in the rig; `{"frame": "base" | "rig", "pose": …}` places it
  anywhere else. The report says how high the target is above the table in each view and whether
  a view's target reaches below it.
- **The images** are photometric renders: radiance from the table and the surface, through each
  camera's lens and sensor, to digital numbers, with an automatic exposure per camera.
- **The calibration** is the real run's: the same detector, the same workflow, the same
  configuration changes and device spec.

### Robot poses

calibration-rs refines each view's robot pose with the hand-eye (a small rotation and
translation per view, in the gripper's frame), so the hand-eye and the target pose it gives fit
the corrected poses, not the recorded ones. A replay at the recorded poses puts the board where
the recorded poses and the calibrated hand-eye put it, which is off the real images by the
corrections: on a rig corrected by about 2 mm and 0.3° per view that is some 14 px. `--robot-poses
corrected` renders each view at its corrected pose and writes those poses into the replay's
dataset; [`real blur`](cli.md#real-blur) reports, per camera, how far the detections lie from
their projections with either.

## The cell file

```json
{
  "version": 1,
  "table": { "inner_radius_m": 0.125, "outer_radius_m": 0.35, "power_w": 2.0, "placement": "auto" },
  "ambient_radiance": 0,
  "wavelength_nm": 405,
  "lens_transmission": 0.9,
  "sensor": { "pixel_pitch_m": 5e-6, "resolution": [640, 480], "well_depth_e": 20000, "read_noise_e": 7, "peak_qe": 0.5 },
  "optics": { "f_number": 4 },
  "exposure": { "type": "auto", "fill": 0.7, "min_s": 1e-5, "max_s": 0.1 },
  "target": "as_captured",
  "surface": "library/targets/eink_ed103tc2_antiglare.json",
  "render": { "samples": 256, "bits": 8, "noise": "on" }
}
```

| Field | Meaning |
|---|---|
| `table` | The light table or station: `inner_radius_m`, `outer_radius_m`, `power_w`, `placement` (`"auto"` under an eye-to-hand rig, or `{"frame": "base" \| "rig", "pose": …}`), and optional `kind` (`flat` by default, `direct_ring` with `band_half_width_m`, or `indirect_annular` from `calib-light`: concave PTFE bowl `bowl_rise_m`, outer `side_wall_height_m`, inner matte-black `baffle_height_m`, `reflector_albedo`, and 16-sector `sector_weights`). |
| `ambient_radiance` | A uniform white surround, W/(m²·sr); 0 for the table alone. |
| `wavelength_nm` | The light's wavelength: the sensor's quantum efficiency is taken there. |
| `lens_transmission` | The lens's transmission, 0 to 1. |
| `sensor` | A sensor inline, or a library sensor file. Its pixel pitch sets each camera's lens: a thin lens with the calibrated focal length. |
| `optics` | The f-number; optionally the focus distance (by default the median distance to the target) and a pixel pitch other than the sensor's. |
| `exposure` | `{"type": "fixed", "exposure_s": …}`, or automatic per camera: the exposure at which the brightest 0.1 % of a camera's pixels fill `fill` of the well, clamped to `[min_s, max_s]`. |
| `target` | `"as_captured"` (the real board), or another board drawn at the same place. |
| `surface` | The target's optics (white and black reflectance, a specular front, a cover) inline, or a library target's. |
| `render` | Samples per pixel, the images' bit depth, and the sensor's noise (`"on"`, or `"off"` for a noise-free linear sensor). |

The examples are `examples/cell_table.json` (an E-Ink target over the table),
`examples/cell_table_cover.json` (the same under a 1.6 mm clear cover),
`examples/cell_closure.json` (the closure cell below) and `examples/cell_table_blur.json` (the
first with blur, [below](#blur)). The file formats are in
[File formats](formats.md); the light table, surfaces and covers in
[Rendering](rendering.md#light-tables-surfaces-and-covers).

## Blur

A replay's images are pinhole renders, sharp everywhere, while a real camera's are blurred by
defocus over its plane of best focus, by diffraction and by its lens: the sharp replay finds
features the real images do not have. A cell of version 2 can blur them (`blur`):

```json
"blur": {
  "pupil_magnification": 2.3,
  "focus": { "distance_m": 0.3, "reference": "entrance_pupil" },
  "floor_sigma_px": 0.3,
  "cameras": { "cam3": { "f_number": 5.6 } }
}
```

| Field | Default | Meaning |
|---|---|---|
| `enabled` | true | false keeps the section and renders sharp images. |
| `pupil_magnification` | 1 | The lens's `m_p`, exit over entrance pupil. It sets the physical sensor tilt behind the calibrated one (`tan τ = m_p tan τ′` about one axis) and the exit pupil's size. |
| `focus` | the cell's focus | Where the lens is focused: `distance_m` from `reference`, one of `datum` (the image plane, the default), `front_principal_plane`, `entrance_pupil`. Without it, the cell's `optics.focus_distance_m` (or its default, the median target distance) from the image plane. |
| `f_number` | `optics.f_number` | The f-number of the blur. |
| `floor_sigma_px` | 0 | The camera's blur beyond defocus and diffraction (aberrations, the print), σ in px. |
| `detector_ratio` | 1 | The detector's σ per model σ ($k_d$, gate G25.3): reported, not rendered. |
| `supersample` | 4 | The render's supersampling while blurring (1–8); the cost and error of each are in [Rendering](rendering.md#blur). |
| `margin_px` | 32, or the blur's reach | How far beyond the frame the render reaches for the light the blur brings into it (px). Left out, it is 32, or the farthest the blur could reach at any capture when that is more. A margin given binds: an image whose blur could reach farther is refused before the render: the targets exactly, with anything behind them at its farthest (the blur at infinity bounds every surface beyond half the focus distance). A nearer surface is checked after the render. Raise it for a strongly defocused camera; the refusal names the margin needed. |
| `cameras` | — | Per camera id, any of `pupil_magnification`, `focus`, `f_number`, `floor_sigma_px`, `detector_ratio` over the values above, and `tilt_azimuth_deg`: the physical sensor tilt turned that far about the optical axis from where the calibrated tilt puts it (it turns the plane of best focus; the projection stays the calibration's). |

Each camera keeps its calibrated projection: the blur takes from the cell only what a calibration
does not give. Its lens is the thin lens of that `m_p` and f-number whose image, focused as the
cell says, has the calibration's focal length in pixels; the sensor's physical tilt is the
calibrated tilt converted by `m_p`. The images are then blurred as
[Synthetic images](models/synthetic_images.md#blur) describes. The ground truth stays the chief
rays' projection: what the blur does to a feature's centre is the detector's bias in the report.
The report lists each camera's blur (`cameras[].blur`). A version 1 cell, which has no blur,
reads as before; a cell with `blur` must say version 2.

### A real camera's blur

[`etendue real blur`](cli.md#real-blur) fits these values from the real run itself: the blur
calibration-rs's detector measured at every feature, against the blur the replay would render
there. It writes the cell with each camera's fitted pupil magnification, focus, tilt azimuth,
floor and rendering f-number:

```bash
etendue real blur runs/real --cell examples/cell_table.json -o runs/blur
etendue real replay runs/real --cell runs/blur/cell.json --robot-poses corrected -o runs/replay_blur
```

Only the product of the detector ratio and the aperture shows in the measured blur, so the
f-number is stated (the cell's) and the ratio fitted. The replay's own detector reads its
rendered discs with its own ratio, so each camera is rendered at the f-number that gives the
fitted product under that ratio. When the real run measured its blur, the replay's report
compares the two (`blur`): σ per camera and per feature, detections per camera and per view, the
planes of best focus, the ratios, the residuals and the noise laws. The replay's side is read
against its truth (its detections where its ground truth puts the board), so the comparison does
not need the replay's calibration to succeed; `real blur --replay` writes it for a kept replay.

### Limits of the fit

What `real blur` fits is a model of the measured blur, and some of its numbers mean less than
they seem:

- **One detector ratio per camera and run.** The ratio $k_d$ is fitted once per camera, with no
  dependence on σ or on the pattern. On a real rig the same cameras needed different ratios for a
  plain and a coded ring grid; at equal σ the difference stayed on some cameras and vanished on
  others, so it is partly the σ range each pattern covers. Each run gets its own fit.
- **The replay's detector ratio is assumed.** The cell renders at the f-number that gives the fitted
  $k_d \cdot A$ under `--render-ratio` (by default the board's from gate G25.3, measured untilted).
  The replay's detector then reads its own renders with its own ratio, which on tilted cameras
  came out a few per cent away from the assumed one (lower on a plain ring grid, higher on a coded
  one), and the replay's σ is off by as much. The comparison reports the replay's actual ratio
  (`replay_render_ratio`).
- **The floor holds the detector's own minimum.** The fitted floor is everything beyond defocus,
  diffraction and the pixel, the detector's minimum σ on a sharp image included (about 0.56 px on
  a rendered ring grid). The replay renders that floor and its detector adds its minimum again; on
  an in-focus rig, whose σ is close to that minimum, the replay's σ comes out several per cent
  high.
- **Truncated features.** Only the features the detector finds are fitted. Where the blur is large
  the detector loses the weakest features first, so the measured σ at the largest blur is biased
  toward what survives.
- **Two kinds of standard error.** `sigma` is Gauss–Newton's on the inliers and takes every feature
  as independent; the features of one view share its pose and its light, so it understates the
  uncertainty (the even and odd halves disagree by about twice as much). `cluster_sigma`, a
  jackknife over the views, allows for that and is the one to quote; it needs five views. A
  camera's defocus counts as determined only when both are under half the value.
- **Effective parameters.** The pupil magnification and the tilt azimuth place the plane of best
  focus; they are what makes the model's plane match the blur, not measurements of the lens.
  The ratio and the f-number enter only as a product ($k_d$ and the f-number are exactly
  degenerate), and $k_d$ trades against $m_p$ (their errors correlate). With the azimuth free the
  model spans every plane, so its plane agrees with the plane fitted free of the model by
  construction; `--fixed-tilt` keeps the calibrated direction and tests it.
- **The cover.** The board is seen through the cover the calibration states: points are projected
  through it and their defocus is that of the pattern's image through the slab (a slab of
  thickness $t$ and index $n$ lifts it by $t(1 - 1/n)$ along the line of sight, to first order
  off the axis). The cell carries the cover so the replay renders it. Its blur depth, though, is
  read from the render's depth pass, which stops at the cover's top face rather than at the lifted
  image: a covered replay's blur is computed for a surface $t/n$ nearer than the image the real
  lens sees.

## The report

`replay_report.json` in the output folder holds:
- **per camera**: its lens, its exposure (and whether it was clamped), the share of saturated
  pixels, the paper and ink levels around the features with their Michelson contrast
  `(W − B)/(W + B)`, the features found of those visible, and how far the detected features lie
  from their true pixels (RMS);
- **the calibration against its truth**: the reprojection RMS; per camera the focal lengths and
  principal point, distortion, tilt and pose on the rig; the hand-eye in degrees and millimetres;
  the target pose; an estimated cover's thickness;
- **the hand-eye's two distances.** Eye-to-hand, the hand-eye's translation error carries its
  rotation error times the distance from the robot base to the rig (the lever arm, also
  reported). The rig's position error in the base, free of that lever arm, is reported beside it;
- **the real run's residuals**, for comparison;
- **why a calibration failed**, when it did: a failure is a result, not an error.

The output folder also holds the scene, the ground truth, the render job, the images as a
calibration-rs dataset and the replay's own calibration run, so you can re-render, re-detect or
calibrate it with calibration-rs directly.

## Closure

With no cover and a noise-free sensor, a replay should give back its truth: the images are then
as ideal as a render can make them, and every error is the detector's or the pipeline's. That is
the closure check, reported with every such replay: reprojection RMS ≤ 0.1 px, the hand-eye's
translation within 0.1 mm and its rotation within 0.01° of the truth. `examples/cell_closure.json`
is a cell for it: a matte target lit by a uniform white surround (no table), a generic sensor,
noise off.

The hand-eye is judged without the turn that the reference camera's principal-point error
implies. The rig's frame is that camera's, so an error δc in its principal point is absorbed by
turning the whole rig by about δc/f, which the hand-eye takes; a principal point is the
intrinsic a few views pin worst, and the turn says nothing about the hand-eye itself. Eye-to-hand
the turn also moves the hand-eye's translation, by the turn times the rig's distance from the
robot base. The report gives the hand-eye both ways: `handeye_invariant_mm` and
`handeye_invariant_deg` judged, `handeye_mm` and `handeye_deg` as calibrated.

A replay that closes tells you the cell, the detector and the calibration agree. One that does
not points at the detector on this cell's images: the report's detection RMS against the true
pixels says by how much.

With few views, a hand-eye error over those limits can still be what the views allow: etendue's
own closure gate (G24.4) judges each pose set against its own uncertainty under the detector's
random error, and counts what is beyond it as the detector's bias. One such bias is known: large
rings on a strongly distorting lens have their centres pulled towards the image centre (next
section).

### Ring grids on a distorting lens

calibration-rs fits a ring's centre through the board's homography, without the lens. On a
strongly distorting lens the distortion bends a large ring in the image, and the fitted centre is
pulled towards the principal point: the more, the larger the ring in the image and the farther
from the centre. The calibration absorbs the pull into the focal lengths, the distortion and the
hand-eye, at a small reprojection error, so the residuals do not show it.

Two remedies: smaller rings on such lenses, or the distortion-aware detection, which a run turns on
in its `--config` file ([`real calibrate`](cli.md#real-calibrate)):

```toml
[detector.ringgrid.distortion_aware]
```

The run calibrates once, detects every camera's rings again through the lens it found, and
calibrates again. A replay of such a run calibrates its images the same way, and its report gives
each camera's detections as the result used them. The replay rebuilds the run's views from its
plain detections and checks them against the images the result used: a run whose second
detection kept other views than its plain detections is refused.

calibration-rs shows the gain on ideal synthetic images of real cells (true poses and lenses, no
noise): on a three-camera rig with a large-ring and a small-ring target, the worst focal-length
error falls from 0.90 to 0.17 px and from 0.37 to 0.08 px, and the hand-eye translation error from
0.27 to 0.06 mm.

etendue measured it on rendered closure replays of real rigs: a three-camera rig on a strongly
distorting lens with eight views, once with large rings and once with small ones, and a six-camera
rig with tilted sensors and a coded ring grid. Off → on, the result is mixed:
- **Better on all three**: the ring centres, from 0.082–0.089 to 0.026–0.027 px of their truth
  (large rings), 0.042–0.046 to 0.021–0.022 px (small) and 0.059–0.063 to 0.021–0.022 px
  (coded), with 4–8 % more rings found; the worst focal-length error, 0.82 to 0.20 px, 0.42 to
  0.16 px and 0.46 to 0.08 px; the hand-eye translation, 0.29 to 0.12 mm, 0.059 to 0.020 mm and
  0.067 to 0.014 mm; the three-camera rig's position in the robot base, 0.24 to 0.036 mm and
  0.13 to 0.032 mm.
- **The hand-eye rotation as calibrated worse on two of three**: 0.0077° to 0.0167° (large rings)
  and 0.0039° to 0.0066° (coded); 0.0181° to 0.0149° (small rings).

Why the rotation: the rig's frame is its reference camera's, and an error δc in that camera's
principal point is absorbed by a rotation of the rig of δc/f, which the hand-eye takes. Eight
views pin that principal point poorly, with the option or without. With the option the large
rings' reference camera's principal point went from 0.06 to 0.24 px off its truth, while the
worst camera's improved from 0.35 to 0.18 px. Take the reference camera's δc/f out of the
hand-eye rotation and 0.0015–0.0031° is left in every case, off and on: the rotation the closure
judges. With the turn removed from the translation too, the three-camera rig's closure fails
with the option off (0.26 mm large rings, 0.14 mm small: the focal lengths' bias) and passes with
it on (0.03 mm both; the large rings' 0.12 mm as calibrated was the turn times the rig's 0.42 m
distance from the robot base); the six-camera rig's passes either way.

So the option removes most of the pull from the ring centres, and the intrinsics and translations
that depend on them follow; it does not by itself correct a hand-eye rotation on a real cell, which
rests on the reference camera's principal point. Its cost is the calibration's run time: 3.7 to
5.4 times as long (one plain and four lens-mapped detections per image, and a second
calibration).

## Covers

A protective cover over the target (a glass or plastic slab) changes the images in three ways:
- it **shifts** every feature by refraction, by up to a few pixels at oblique views;
- it **darkens** the print, as a wet surface is darker than a dry one;
- it **mirrors** the light: about 4 % of the light table's radiance comes back off its top face,
  a sharp image of the table on a clear cover, a blurred one on an anti-glare cover.

The replay renders all three. `--cover-model` says what the calibration knows about the cover:

| `--cover-model` | The calibration |
|---|---|
| `none` | ignores the cover; the poses and intrinsics absorb its shift |
| `stated` (the default with a cover in the cell) | models a cover of the cell's thickness and refractive index |
| `estimate` | models a cover of the cell's index and estimates its thickness, starting from the cell's |

Where the table's mirror image falls on the target, and why the print is darker, is in
[The camera equation](models/photometry.md#a-cover-over-the-light-table).

### What a cover does over the light table

A six-camera rig on the robot, the recommended table (125–350 mm, 2 W) fixed under it, looking
up through the hole at an E-Ink ring grid 0.11–0.19 m above it, replayed under no cover, a 0.7 mm
and a 1.6 mm clear cover and a 1.6 mm anti-glare cover:

- **With the cover stated or estimated, every cover calibrates as well as the bare target**:
  the hand-eye within 0.018–0.022 mm and 0.0023–0.0045° of the truth under a cover, 0.023 mm
  and 0.0043° bare.
- **Ignoring the cover costs the most.** Its refraction goes into the focal lengths (up to 2.7 px
  off for 1.6 mm) and the poses: the hand-eye 0.02–0.05°, 6 to 24 times the modelled
  cover's. `estimate` recovers a clear cover's thickness to within 1 %.
- **The cost of a clear cover is features.** About 43 % of the target lies in the table's mirror
  image on this station; there fewer rings are found (62–63 % of those visible, 70 % bare), and
  overall 66–67 % against 72 %. The rings that are found are found as accurately as elsewhere.
- **An anti-glare cover loses no features**: its finish spreads the table's image thin. Its
  contrast is the lowest, and it calibrated as well as the bare target.
- **The automatic exposure follows the glare**: under a cover it is set by the bright mirror
  image, so the print ends about a sixth darker than bare.
- **A plain ring grid can be misassigned where the glare's edge crosses its anchor.** In one view
  of the 1.6 mm clear cover the edge of the table's mirror image runs across the grid's anchor
  dots, and the detector anchored the grid wrongly in 3 of 10 renders of it (and not at all in
  5): every ring of that image was assigned to the wrong ring, and that one image stopped the
  calibration. More samples did not help. A coded ring grid needs no anchor: the same rig's
  coded target under the same cover found no wrong ring and calibrated as bare, so it is the
  safer target under a cover.

### Samples under a cover

Light reaches a covered print only through the glass, which a path tracer samples poorly: at 256
samples per pixel a covered render's paper is about 10 % noise per pixel, ten times a real
sensor's, and the detections are about 0.06 px from the truth against 0.03 bare. The noise halves
for every four times the samples:

| Samples per pixel | Paper noise per pixel | Detection error (RMS) |
|---|---|---|
| 256 | 10 % | 0.058 px |
| 1 024 | 5 % | 0.037 px |
| 4 096 | 2.6 % | 0.025 px |
| 16 384 | 1.4 % | 0.024 px (the bare target's) |

Replay a covered cell at 1 024 samples or more (`examples/cell_table_cover.json` does; the report
notes a covered cell rendered with fewer). A failed calibration under a cover is worth a look at
the report's detections first: a whole image of misassigned rings (above) is not a sample-count
problem.
