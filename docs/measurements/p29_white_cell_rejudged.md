# P29: the white cell re-judged, with the machine in the render

**In short.**
- **The light changes the marker-centre error, not the calibrated model.** On the six-camera rig
  every rendered set-up calibrates to the same model error against the truth: 0.089–0.091 px per
  axis plain, 0.059–0.062 px with `distortion_aware`. The centre error after the per-view affine
  part is what the light moves: 0.048 px under the soft table, 0.063 px in the cleanest white
  cell, 0.099 px in the white cell with a white kit.
- **The soft light table stays the recommendation**, now serviceable: luminous from r 160 to
  420 mm (raised-cosine ramps 100 / 120 mm), 30 mm below the cameras' pupil plane, nothing of the
  light within 150 mm of the sensor's axis. 13.0 W at 405 nm. The buildable size, an outer radius
  of 360 mm that clears the robot's pedestal, probes at 10.0 W and is the most even table variant
  (2.0×); it was probed, not rendered.
- **The white cell is not rejected on accuracy.** It loses on centre error, on power (32–88 W
  against 13 W, at walls of 0.90) and on its sensitivity to the walls' reflectance (167–712 W at
  0.56).
- **The veil drives the centre error.** The cover's mirror image of a bright surround is what
  separates the set-ups; where it is dark, an enclosure's centres come close to the table's.
- **Limits.** One seed, synthetic renders only, the six-camera rig only (the three-camera rig was
  not rendered again), no bowl diffuser, the e-ink's 405 nm reflectance assumed. Nothing here has
  been checked on the real station.

## Why it was re-judged

The earlier verdict, "the white cell and its variants are the line to stop" (calib-light's
`docs/illumination_concepts.md`, from [p29_station_realistic.md](p29_station_realistic.md) and
[g28_white_cell.md](g28_white_cell.md)), rested on narrower evidence than it stated:
- **One implementation.** Every cell arm had strips in coves under the ceiling and a dark sensor
  housing. Where the LEDs sit, the colour of what stands in the cell and the floor were each
  tried once or not at all.
- **Ranked on the reprojection residual.** P29 step 4 ranked the arms by mean reprojection and
  by centre error. Its own model error against the truth, the quantity a calibration is for, was
  the same in every arm (0.090–0.092 px per axis plain) and did not rank them.
- **An idealised machine.** The arms had no robot pedestal, column, holder or service access, and
  the table's ring came to 90 mm from the sensor's axis, where a sensor could not be exchanged.

## The decisions reviewed

Each choice the earlier verdict fixed was opened explicitly:
- **Where the LEDs sit.** Strips in coves under the ceiling (P28's cell) against strips washing
  the walls at the end effector's height, each behind a baffle (wall wash).
- **The kit's colour.** A dark kit (robot and pedestal 0.25; column, sensor housing and holder
  0.10) against a white kit (all of them 0.80, the robot included). Lens fronts and laser windows
  are 0.03 in every set-up.
- **The floor.** White (0.90) against a dark disc (0.03, r 250 mm about the sensor's axis),
  sized to the target's mirror cone.
- **A service keep-out.** Nothing of the light (emitter, diffuser, baffle, cover plate) within
  150 mm of the sensor's axis, so sensors of different sizes are exchanged from above. A 200 mm
  keep-out was probed.
- **The machine in the render** (phase 2): profile frame, plate, robot pedestal, the rig's
  column and quick-release plate, the sensor's housing and lens fronts, the reader's body and its
  holder on the flange, cabinet, door and the strips' hardware. In the cells the sensor stands in
  a drum (r 200 mm).

Every set-up gets the power that puts the median target irradiance over the pose set at
9.4 W/m² (9.38, the table's), from irradiance probes. The walls are rendered at 0.90; their power
at 0.56 comes from probes.

## Phase 1: six idealised arms

The 1 m cell with the robot inside, or the bare table; no other machine parts. Six-camera rig,
36 views. The table and ceiling arms are P29 step 4's (two-seed means); the wall-wash arms are
new, one seed.

| arm | power at 405 nm | veil, median (worst view), DN | Michelson contrast | whole markers found | reprojection, mean 2-D | centre error after affine | model error, plain / `distortion_aware` |
|---|---|---|---|---|---|---|---|
| table, ring from 90 mm | 6.9 W | 8.3 (30) | 0.53 | 69.2 % | 0.056 px | 0.048 px | 0.090 / 0.0605 px |
| ceiling strips, dark kit | 30.0 W | 49 (58) | 0.28 | 67.0 % | 0.073 | 0.082 | 0.091 / 0.0602 |
| ceiling strips, white kit | 14.8 W | 37 (43) | 0.30 | 70.6 % | 0.078 | 0.086 | 0.092 / 0.0559 |
| wall wash, dark kit | 18.0 W | 41 (55) | 0.31 | 67.6 % | 0.075 | 0.089 | 0.088 / 0.0588 |
| wall wash, white kit | 9.9 W | 35 (43) | 0.31 | 70.0 % | 0.078 | 0.085 | 0.093 / 0.0558 |
| wall wash, dark kit, dark floor | 23.1 W | 4.6 (65) | 0.49 | 70.0 % | 0.064 | 0.0625 | 0.092 / 0.0605 |

What phase 1 shows:
- **The LEDs' place matters for power, not for accuracy.** The wall wash needs 18.0 W against
  30.0 W (dark kit) and 9.9 W against 14.8 W (white kit). The model error moves by at most
  0.0015 px; the centre error by up to 0.008 px (the wall wash worse with the dark kit, equal with
  the white kit). The irradiance's max/min over the probe poses is 1.84× (ceiling) against
  1.91× (wall wash) with the dark kit; the white kit makes it 1.36×.
- **The floor is what matters for the image.** The dark disc takes the veil's median from 41 to
  4.6 DN and the centre error from 0.089 to 0.0625 px, for 28 % more power.
- **The white kit gives the best `distortion_aware` model** (0.0558–0.0559 px, 0.003–0.005 px
  below the dark-kit arms) and the lowest enclosure power, at the second-worst veil.
- **The model error is the same everywhere**: 0.088–0.093 px plain.
- The table and ceiling arms' two seeds differ by 0.0002–0.0024 px in centre error after affine.

## Phase 2: serviceable set-ups with the machine

Six-camera rig, 36 views and 36 laser frames, one seed. S2 was probed only: its power and veil
are dominated by S3's.

| six-camera rig, 36 views | S1 soft table | S3 wall wash, dark kit, dark disc | S4 wall wash, white kit | S2 ceiling coves, dark kit (probes only) |
|---|---|---|---|---|
| optical power, walls at 0.90 | **13.0 W** | 82.4 W | 32.3 W | 87.5 W |
| optical power, walls at 0.56 | no walls | 281 W | 167 W | 712 W |
| irradiance max/min over the probe poses | 2.2× | 2.8× | 1.74× | 2.8× |
| whole markers found | 67.7 % | 68.1 % | 69.3 % | – |
| views lost (under 80 % found) | 17 of 36 | 16 | 17 | – |
| white / black at the markers, DN | 70.5 / 20.0 | 66.5 / 19.0 | 85.0 / 35.9 | – |
| Michelson contrast, median | 0.57 | 0.52 | 0.41 | – |
| veil, median (worst view), DN of 255 | 0.14 (4.2) | 3.3 (68) | 23.7 (51) | 11 (81) |
| brightest mirrored patch, DN of 255 | 208 | 148 | 88 | 126 |
| centre error, RMS per axis: raw / after affine | 0.101 / **0.048** px | 0.110 / **0.063** | 0.134 / **0.099** | – |
| reprojection, mean 2-D | 0.058 px | 0.065 | 0.089 | – |
| model error against the truth, plain / `distortion_aware` | 0.089 / **0.0615** px | 0.091 / **0.0619** | 0.091 / **0.0591** | – |
| hand-eye | 0.015° / 0.150 mm | 0.014° / 0.079 mm | 0.012° / 0.106 mm | – |
| rig extrinsics, worst camera | 0.046° / 0.127 mm | 0.064° / 0.157 mm | 0.039° / 0.154 mm | – |
| laser plane normal, worst / median camera | 0.019° / 0.009° | 0.045° / 0.008° | 0.025° / 0.015° | – |
| laser plane distance, worst / median camera | 0.068 / 0.053 mm | 0.073 / 0.058 mm | 0.080 / 0.067 mm | – |
| wall time of the realisation | 3221 s | 5825 s | 4778 s | – |

The set-ups:
- **S1, soft table, serviceable.** An annulus luminous from r 160 to 420 mm with raised-cosine
  ramps of 100 mm (inner) and 120 mm (outer), an opal diffuser 30 mm below the pupil plane, a
  black well wall at r 150 mm from the plate up to the diffuser; dark surroundings, no enclosure;
  sensor housing 0.10.
- **S2, ceiling coves.** P28's cell (1 m, on the plate, walls 0.90) with cove strips, dark kit.
- **S3, wall wash, dark kit, dark disc.** The design cell's wall-wash strips at the end
  effector's height in white baffles (0.90); dark kit; the dark disc as the drum's top ring
  (150–200 mm) and a floor ring (200–250 mm), both 0.03. Drawn black, the same baffles absorbed
  most of the light: 169 W by the irradiance rule.
- **S4, wall wash, white kit.** S3 with the white kit (robot, pedestal, column, housing, drum,
  holder 0.80) and no dark disc.

No set-up occludes a laser stripe point: 4105 of 4105 in each, as in the open arm.

What phase 2 shows:
- **S1 matches the idealised table** (phase 1's first row) on centre error (0.048 against
  0.048 px), reprojection (0.058 against 0.056), `distortion_aware` model error (0.0615 against
  0.0605) and the laser planes, for about twice the power (13.0 against 6.9 W) and 1.5 points of
  markers found (67.7 against 69.2 %).
- **S1's weak point**: in tilted poses the cover mirrors part of the ring, and that patch reaches
  the top code in 11 of 36 views. Those views still have 0.051 px centre error after affine
  (0.047 px in the other 25).
- **S3 is the cleanest enclosure**, but its dark machine parts absorb the light the target would
  get: 82 W at walls of 0.90, 281 W at 0.56. Its views with a veil under 15 DN (11 of 36) have
  0.068 px centre error after affine, against 0.049 px for S1's in the same bin.
- **S4 has the most even irradiance (1.74×) and the lowest enclosure power**, but the even veil
  shows the black lens fronts in the cover as dark spots among the markers. Its centre error at
  75 mm is 0.19 px after affine (S1 0.070, S3 0.081). Its `distortion_aware` model error is the
  best by 0.002–0.003 px, on one seed.
- **S2** needs 87.5 W for a worst-view veil of 81 DN; S3 does the same job with less of both, so
  S2 was not rendered.

## The buildable soft table: probes

Irradiance probes (15 six-camera poses, cameras 0 and 3, 30 views; both inks 0.2, no cover) and
veil probes (the rendered poses, 12 views; inks 0 under the cover). The robot's pedestal stands at
r 0.38–0.54 m on its side of the axis, so the 420 mm ring overlaps it.

| variant | power | irradiance max/min | veil, median (worst view), DN | brightest mirrored patch, DN |
|---|---|---|---|---|
| r 160–420 mm in the pupil plane | 16.0 W | 3.6× | 0.15 (1.6) | 262 |
| **r 160–420 mm, 30 mm below (S1, rendered)** | **13.0 W** | **2.2×** | **0.14 (4.2)** | **208** |
| the same with a 40 mm inner ramp | 13.4 W | 3.2× | 0.15 (2.1) | 191 |
| **outer radius 360 mm** (outer ramp 100 mm), clear of the pedestal | **10.0 W** | **2.0×** | 0.15 (0.55) | 260 |
| r 160–420 mm with the housing cut flat at 160 mm toward the robot (D-cut) | 17.4 W | 2.3× | 0.14 (4.2) | 278 |
| a 200 mm keep-out (ring from r 210 mm, inner ramp 90 mm) | 17.3 W | 2.5× | 0.14 (0.54) | 363 |

A patch above 255 DN would clip on its own. The probes say:
- **Outer 360 mm** is the buildable table: the least power and the most even irradiance of the
  table variants, with a brighter mirrored patch than S1 (260 against 208 DN).
- **The D-cut** keeps the 420 mm ring past the pedestal at 34 % more power, less evenly, with a
  brighter patch; the 360 mm ring needs no cut.
- **A 200 mm keep-out** costs 33 % more power and makes the mirrored patch saturate. 150 mm is
  the better choice.

## Conclusions

1. **The light changes the marker-centre error, not the calibrated model.** Every rendered
   set-up of phase 2 calibrates to 0.089–0.091 px plain and 0.059–0.062 px `distortion_aware`
   against the truth; hand-eye, rig and laser planes differ by small amounts in no consistent
   order. Ranking set-ups on the reprojection residual, as P29 step 4 did, ranks their centre
   error, not their calibration.
2. **The soft table stays the recommendation**, now with r 160–420 mm (buildable outer 360 mm),
   30 mm below the pupils and a 150 mm keep-out: the cleanest images (veil 0.14 DN, centre error
   0.048 px) at the lowest power (13.0 W; 10.0 W buildable).
3. **The white cell is not rejected on accuracy.** It calibrates as well against the truth. It
   loses on centre error (0.063–0.099 px against 0.048), on power (32–88 W against 13 W) and on
   the walls' reflectance, which it depends on: at 0.56 instead of 0.90 it needs 5–8× the power
   (S4, S2) or 3.4× (S3).
4. **The veil drives the centre error.** Over the nine arms the centre error after affine
   follows the veil (0.048 px at 0.14–8 DN, 0.063 px at 3–5 DN, 0.082–0.099 px at 24–49 DN). In
   phase 1's dark-floor cell the views with a veil under 15 DN had 0.049 px, the table's, and
   those above 40 DN 0.087 px; in phase 2's S3 the views under 15 DN had 0.068 px.
5. **Blur against the marker pitch, not light, limits what is found.** Whole markers found fall
   from 90–96 % at 75 mm to 56–58 % at 175 mm under every set-up, as P29's pitch check found
   ([p29_exposure_and_pitch.md](p29_exposure_and_pitch.md)). The plain model error falls from
   0.18–0.20 px at 75 mm to 0.05 px at 175 mm in every set-up.

## Limits

- **One seed** and one pose set per phase-2 set-up and per new phase-1 arm. The earlier arms'
  two seeds differed by up to 0.0024 px in centre error after affine.
- **Synthetic.** Renders only; nothing has been checked on the real station. The strongest check
  is still real: the same captures under office daylight and under the station's light.
- **The three-camera rig was not rendered again.** In every earlier arm it reached 0.017–0.021 px
  mean reprojection with 96–97 % of the markers found.
- **A bowl diffuser was not tested** (it needs a light kind etendue does not render), nor
  phase-shifted display patterns. Polarisers were excluded on purpose.
- **The e-ink's reflectance at 405 nm (white 0.20, black 0.025) is assumed.** In visible light
  the e-ink is about twice as bright, which would favour any diffuse light more than this shows.
- **The white kit assumes the robot itself is white (0.80).**
- **No paired comparison.** The earlier records' per-marker data was trimmed, so set-ups are
  compared through aggregates only, not marker for marker.
- Probes at reduced samples: the 0.56-wall powers at 64 samples, the buildable-table variants at
  64 (irradiance) and 128 (veil).

## When and where

- **Measured** 2026-12-20/21 on commit `5bf56dcb2255d5edd9218937aec9b4021a386a57` (main, after
  P29's exposure and pitch checks). This record adds no code.
- **Render**: Blender 5.2 (the pinned series), Cycles on the GPU, **256 samples**, seed 0, every default of main
  (next-event light through the cover, the cover's mirror image as its own layer, supersampling 2,
  an enclosure by final gather); the measured sensor and the fitted real lenses as in
  [p29_station_realistic.md](p29_station_realistic.md).
- **Detection and calibration**: calibration-rs 1.5.0, as P29 step 4: `etendue detect
  --ringgrid-centers photometric`; `etendue calibrate --cover-model auto` (`rig_handeye`, and
  `rig_handeye_laserline` for the laser rows); calibration-rs's dataset runner plain and with
  `detector.ringgrid.distortion_aware` for the model error.
- **Rig**: the six-camera six-laser rig only; 6 poses (level and tilted up to 24°, 75 to
  175 mm above the housing), 36 views and 36 laser frames.
- **What is measured**: as [p29_station_realistic.md](p29_station_realistic.md#what-is-measured).
  The brightest mirrored patch is the 99th percentile of the veil probe's frame, worst view.
- **Scripts and data**: local and git-ignored. Private data enters only as the fitted lens
  parameters and the measured readouts, as in P29 step 4; only aggregates are given here.
