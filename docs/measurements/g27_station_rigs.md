# G27.1: a rig's laser assembly, on the nominal ring and on a real rig

An inspection ring is built so that, on a surface square to the rig's axis, each laser's line
runs along its camera's image rows and the lines of all the lasers close a regular polygon
around the axis. `etendue-core::assembly` measures both for the rig a library design expands to
(P27 step 1): at each height, the stripe of laser `i` in camera `i` at its point nearest the
principal point (its pixel, the angle of its tangent from the image +X, whether it is lit and in
the image), and the polygon whose vertices are where neighbouring lines meet.

This is geometry: no image is rendered and no detector runs. It says where a stripe is and how it
lies, not how well it would be extracted.

## When and where

- Measured 2026-12-16 on an Apple M4 Pro, rustc 1.95.0, calibration-rs 1.4.0.
- etendue branch `station/real-rigs`, commit `9d1d2f8`.
- Nominal (CI): `cargo test -p etendue-core --test assembly -- --nocapture`.
- A real rig (local, private data):
  `ETENDUE_STATION_RUN=<run> ETENDUE_STATION_PLANES=<planes.json> cargo test -p etendue-cli --test station -- --ignored --nocapture`.

## The gate

Over the ring's working range (80 to 190 mm ahead of the entrance pupils):

| Check | Limit |
|---|---|
| every stripe's angle from its camera's image rows | under 1° |
| every stripe lit and in its image | at every height of the range |
| the polygon's sides, `(longest − shortest) / mean` | under 1 % |
| the polygon's centre | on the rig's axis |

## Nominal ring (`examples/library/rigs/ring6_laser.json`): PASS

Six cameras tilted 22.5°, pupils on a 66 mm ring, 8 mm lenses on sensors tilted −5° about the
image +X, images read from outside the ring (`image_x: tangential_cw`); six lasers 34 mm from the
axis leaning 8.5° towards it.

| Quantity | Value |
|---|---|
| stripe angle, worst | 1.9e-8° |
| polygon side spread, worst | 3.9e-15 |
| polygon centre from the axis, worst | 3.8e-18 m |
| polygon inradius, 80 mm to 190 mm ahead of the pupils | 21.00 mm to 4.47 mm |
| triangulation angle (the camera's ray to the stripe against the laser's plane) | 9.4° to 20.8° |
| heights at which every camera sees its stripe (rig frame; the pupils are at 7.8 mm) | 70 to 296 mm |
| the lit line in the image | over nine tenths of the image's width at every height |

A design is exact, so this checks the layout's construction and the measurement, and it is what a
change to either must keep. The test also shows that the measurement sees a fault: a camera with
its image +X along the radius has its lines at 90°, and one laser displaced by 2 mm and turned 3°
tilts its own line by more than 1° and spreads the hexagon's sides by more than 5 %.

## A real six-camera six-laser rig (aggregates)

The rig is the component `etendue real station` writes from a kept run of a private dataset: the
cameras as calibration-rs calibrated them, the laser planes from the device vendor's own
calibration, each plane taken in its own camera's frame from the vendor's file and attached to
the calibrated camera. The two calibrations agree on the cameras' poses within 0.42° and 0.73 mm.

| Quantity | Value |
|---|---|
| pupils from the axis | 65.98 mm (65.95 to 66.03) |
| tilt to the axis | 22.59° (22.34 to 22.87) |
| image +X | against the ring's counter-clockwise tangent, within 0.25° (`tangential_cw`) |
| each plane in its own camera's frame | normal within 0.4° of (0, −0.969, 0.248), 32.8 to 33.1 mm from the pupil |
| **stripe angle, worst, 80 to 190 mm** | **0.43°: PASS (limit 1°)** |
| heights at which every camera sees its stripe | 60 to 231 mm: PASS (covers the range) |
| triangulation angle | 9.5° to 21.1° |
| polygon inradius, at 80 mm and at 190 mm | 21.03 mm and 4.93 mm |
| **polygon side spread, at 80 mm and at 190 mm** | **3.0 % and 29 %: over the nominal 1 %** |
| polygon centre from the axis, worst | 0.60 mm |

**The polygon is not regular to 1 %, and the limit is not relaxed: it is the nominal ring's.**
The planes' distances from the axis differ between lasers by 0.8 mm at 80 mm and by 1.5 mm at
190 mm (20.6 to 21.3 mm, and 4.1 to 5.6 mm): little against a 21 mm hexagon, a third of a 5 mm
one. The planes cross the axis between 217 and 229 mm, where the polygon shrinks to nothing. Whether that is the device's build
tolerance or the older vendor calibration's error is not known from these files; calibration-rs's
own laser calibration of the same device would tell.

With stated optics (a thin lens at the calibrated focal length) the two calibrated focal lengths
of each camera become their geometric mean, a change of up to 0.49 %; the lasers do not depend on
the optics stated.

## A real three-camera rig (aggregates)

No lasers. Pupils 41.19 mm from the axis (41.00 to 41.32), tilted 4.05° to it (4.01 to 4.08),
image +X as the six-camera rig's. Its images are a 494 × 433 crop of the sensor with the
principal point off the crop's centre; the component keeps both.

## The station's ground truth (local, `etendue gt`, no render)

Both rigs on one upward station, an FR5 presenting an e-paper display with the real captures'
ring grids on its pixel grid; poses from the sphere generator over a cylinder of radius 150 mm,
50 to 300 mm ahead of the pupils, tilts 0°, 12° and 24°, kept when the robot reaches them and
every camera sees at least 5 % of the pattern (13 generators: on the axis and 50, 100 and 150 mm
off it in four directions).

| | six cameras (611 features) | three cameras (152 features) |
|---|---|---|
| poses kept | 297 | 322 |
| on the axis, level, 50 mm | not kept | not kept |
| on the axis, level, 100 mm: features per camera | 92 to 94 | 27 to 29 |
| 150 mm | 208 to 219 | 53 to 61 |
| 200 mm | 328 to 337 | 76 to 89 |
| 250 mm | 374 to 396 | 97 to 111 |
| 300 mm | 372 to 399 | 116 to 128 |
| target centre 50 mm off the axis (all heights and tilts): median, and the median of the worst camera | 229, 171 | 69, 51 |
| 100 mm off the axis | 155, 94 (along the station's y only; along its x no pose is kept) | 50, 23 |
| 150 mm off the axis | no pose kept | 18, 9 |
| hidden by the robot (elbow up) | none | none |

Laser stripes of the six-camera rig in the ground truth, by a line through each stripe's pixels
in the image: on a level target on the axis every camera sees its stripe from 100 to 200 mm, and
the worst angle from the image rows is 0.41° (0.51° on the real run's own poses, 90 to 190 mm). Over
every level target, off the axis too, it is 1.16°. At 250 and 300 mm no stripe is in the ground
truth: the planes have crossed the axis, and the fans, sized to the working range, reach 234 mm
from their emitters. A tilted target turns the stripes, as it must: up to 4.0° at a 12° tilt on
the axis and 8.1° at 24°.

The volume's border is where the rigs' fields end, not where the station fails: 50 mm is inside
the six cameras' convergence, and a target 150 mm off the axis is outside the six-camera rig's
field at every height.
