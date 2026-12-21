# The white cell against the light table, rendered (P28 step 3)

> **Re-judged, 2026-12-21** ([p29_white_cell_rejudged.md](p29_white_cell_rejudged.md)). This
> record is kept as measured. Its recommendation tested one cell (strips in ceiling coves, a dark
> housing) and is not a rejection of white cells on accuracy. With the LEDs' place, the kit's
> colour, the floor, a 150 mm service keep-out and the machine in the render opened, every set-up
> calibrates to the same model error against the truth on the six-camera rig (0.089–0.091 px
> plain, 0.059–0.062 px `distortion_aware`). The light moves the marker-centre error: the soft
> table 0.048 px, the cells 0.063–0.099 px, set by the cover's veil. The soft table stays the
> recommendation, for the cleanest images at the lowest power; a white cell loses on centre
> error, power and its sensitivity to the walls' reflectance.

A characterisation, **no gate**. P28's candidate was a matte white 1 × 1 × 1 m cell, the robot
inside, lit indirectly by LED strips, so that light reaches the target from everywhere at once:
"a uniform veil, with no edge for a detector to find". This record renders it against the
station's soft light table ([station_design.md](station_design.md), arm A) on the same poses,
with the same sensor model, detector and calibration, and reads the target's irradiance, the
veil the cover shows, the detection and the calibration, the laser frames and the LED power.

**Result in one line:** on renders the cell detects and calibrates **as well as the table, not
better** (six-camera sensor: 80.3 % of whole markers against 80.4 %, centre σ 0.09 against
0.08 px), for **2.6 to 48 times the table's optical power at 405 nm** depending on the wall,
and its veil is **not uniform**: the cover mirrors the sensor's dark housing against the bright
floor, an edge 5 times the table's (tier-2 measure 0.79 against 0.16, median view), and the
veil's share of the white level is 0.38 against 0.01. The premise does not hold: under a
uniform surround the covered target's contrast is capped near 2.4:1 at 405 nm by Fresnel's 4 %
alone, and the housing in the middle of the target's mirror view makes the edge.

- **Measured:** 2026-12-18 on branch `p28/white-cell-study`, base commit `912ef8b` (P28 step 2,
  on main as `6ae0f19`, #136) plus this record and its radiosity harness. Blender 5.2.2 LTS, Cycles on the GPU (Metal),
  `etendue` built `--release` from the same tree.
- **Commands:** the pipeline is the station record's (`etendue gt`, `render --photometric`,
  `detect --ringgrid-centers photometric`, `calibrate --cover-model auto`); the cell's empty
  radiosity at the target points is
  `cargo test --release -p etendue-cli --test white_cell_radiosity -- --ignored --nocapture`
  (`crates/etendue-cli/tests/white_cell_radiosity.rs`, inputs in its header). The scenes are the
  station's private documents with a cell added; the scripts that build them read those
  documents and are not committed. Only aggregate numbers are given here.

## The set-up

**The cell.** `EnclosureSpec`, 1 × 1 × 1 m inside, every face matte at ρ, the robot and the
sensor inside: the floor 150 mm under the sensor's pupils (a 0.2 × 0.2 m pedestal under the
robot base, at the kit's reflectance), placed so that every capture and every
move between captures keeps **≥ 142 mm** from the walls and **≥ 215 mm** from the ceiling
(the robot and the reader over the three pose sets span 0.65 × 0.39 × 0.64 m). The light table
is removed.

**The strips.** Four `area` lights, 10 × 800 mm, 30 mm from each wall and 100 mm under the
ceiling (G28.2's), in **coves**: each on a 60 mm deep, 6 mm thick shelf at the cell's
reflectance with a 20 mm lip, facing the ceiling, so that no camera and no mirror ray of the
target reaches a strip. Arm D turns them inward, uncovered. Their power is set for each arm so
that the target's irradiance at the view centres, median over the six-camera set, equals the
table's (9.38 W/m²).

**What stands in the cell** (`parts` with a stated `reflectance`, Lambertian): the sensor
housing, a cylinder 26 mm beyond the outermost camera of each sensor, from the floor to 2 mm
under the pupils;
lens fronts (r 10 mm) and laser windows (r 4 mm) at ρ 0.03; the pedestal. The robot is FR5's
mesh at its stated reflectance. The reader's own housing is not rendered (as before).

| kit | robot, pedestal | housing | arms |
|---|---|---|---|
| dark | 0.25 | 0.10 | A (table), B, D, E, F |
| white | 0.80 | 0.80 | C |

**The arms** (six-camera representative set, 15 poses × 6 cameras = 90 views; heights 75 to
175 mm, tilts 0, 10 and 24°, the station record's poses):

| arm | light | walls ρ | other |
|---|---|---|---|
| A | the soft table, 6.856 W (station record) | none | clear cover |
| B56, B90, B95 | the cell, cove strips | 0.56, 0.90, 0.95 | dark kit |
| C90 | the cell, cove strips | 0.90 | white kit |
| D90 | the cell, strips in view | 0.90 | dark kit |
| F90 | the cell, cove strips | 0.90, floor 0.10 | dark kit (the dark-floor check) |
| EA, EB90 | as A, B90 | | anti-glare cover (20° lobe) |
| Ag, Bg90 | as A, B90 at **525 nm** | | ink 0.42 / 0.028 (calib-light), QE 0.68 |

**The wall materials** (assumptions, not measured here; source: calib-light's material
curves, `calib-light-core/src/annular_geom.rs`, "representative", and its annular study report):

| ρ | at 405 nm | at 525 nm |
|---|---|---|
| 0.56 | TiO₂ white paint (the study's figure; its curve says 0.42) | none of these: the same paint reflects 0.90 |
| 0.90 | BaSO₄ matte coating (0.92) | TiO₂ white paint (0.90) |
| 0.95 | sintered PTFE / Spectralon-like (0.955) | BaSO₄ (0.96); PTFE is 0.98 |

**Photometry**: the station record's (IMX287 template, f/4, 20 ms, gain 1, 8 bits, black
2 DN, each camera's blur; laser frames 90 µs at gain 4). 525 nm: the sensor part's `qe_curve`
(0.68 against 0.52), the ink calib-light assumes there (white 0.42, black 0.028); the table's
power is scaled by 0.238 for the same white electrons from the ink (ink and cover transfer
2.48×, QE 1.31×, photons per watt 1.30×).

### Rendering a cell: the noise, and the surrogate

A cell with hidden strips lights the target only through several bounces, which a path tracer
samples badly. Two seeds of a noise-free 16-bit render give the render's own noise at the
8-bit frame's scale, against the sensor's (shot and read) at the same level (three level views,
one camera):

| | samples | time per image | render σ, bright (dark) | sensor σ, bright (dark) |
|---|---|---|---|---|
| A, the table | 256 | 5.7 s | 0.9 to 3.7 DN (1.4 to 2.4) | 0.8 to 1.1 DN (0.3 to 0.5) |
| B90, the cell | 256 | 4.3 s | 20 to 25 DN (8 to 15) | 0.9 to 1.0 DN (0.4 to 0.5) |
| B90, the cell | 4096 | 52 s | 3.9 to 6.0 DN (2.3 to 4.1) | |
| B90, the uniform surrogate | 256 | 3.3 s | 1.7 to 2.5 DN (1.1 to 1.9) | |

At 256 samples the cell's own noise is 20 times the sensor's; at 4096 still 5 times, at 52 s an
image (16 to 36 times the samples, 14 to 30 min an image, to reach the sensor's). The frames that are
detected are therefore rendered in a **uniform surrogate** of the cell: the cell's faces open,
the strips and their shelves removed, the world a uniform radiance `--ambient L` (Cycles
samples it directly, so 256 samples suffice), everything else as in the cell. This is a model:
it holds if the cell's walls, seen from the target, are close to uniform. Checks:

- **Irradiance**: the cell's target irradiance over the surrogate's, per view, is constant to
  **0.9 %** (B90), 1.2 % (B56), 1.1 % (B95), 0.9 % (D90) standard deviation over the 90 views
  (extremes −3 %, +3 %). With the white kit (C90) 0.9 % against its own surrogate. The dark floor
  (F90) does not fit (8 %): its surrogate is not used.
- **Veil**: per view, the full cell's veil share, largest edge and contrast over the
  surrogate's: medians 1.008, 1.003, 0.994 (10th to 90th percentile 0.97 to 1.38, 0.92 to 1.13,
  0.90 to 1.03; the high ratios are views whose veil is the dark housing's, a few hundredths).
- **Frame levels**: the noise-free 4096-sample cell and the surrogate, same three views:
  bright 91.3 / 125.6 / 118.6 against 91.8 / 125.4 / 122.3 DN, dark 20.1 / 30.2 / 42.6 against
  19.2 / 29.6 / 42.7 DN.
- **Detection**, 30 views (5 poses: 125 and 175 mm level, 125 mm at 10°, 100 and 150 mm at
  24°), the full cell at 4096 samples (28 min) against the surrogate and the table on the same
  views:

  | same 30 views | whole markers found | centre bias (u, v) | σ | P95 | white / black |
  |---|---|---|---|---|---|
  | A, table | 80.2 % | (−0.00, −0.00) px | 0.068 px | 0.17 px | 91 / 28 DN |
  | B90, surrogate, 256 samples | 80.3 % | (−0.00, −0.01) | 0.084 | 0.18 | 121 / 67 |
  | B90, full cell, 4096 samples | 78.4 % | (+0.00, −0.01) | 0.105 | 0.26 | 122 / 67 |

  The levels agree; the full cell finds 2 points fewer and its σ is 0.02 px larger, which is its
  own render noise (still 5 times the sensor's at 4096 samples). Five poses are too few for
  the hand-eye (calibration-rs refuses them), so this check is detection only.

The surrogate's radiance is fixed once for the six-camera set (L = 4.6075 W/(m²·sr) at 405 nm
for the dark kit, 3.5799 for the white kit, 1.097 at 525 nm) and used for every sensor: one
cell at one power, as the table is one light at one power. Because the cell's irradiance and
veil are the surrogate's times a constant at every ρ, **a detection run in the surrogate stands
for every wall reflectance**; the wall changes only the power.

## Irradiance over the envelope

Target irradiance at the centre of each view's visible pattern (a quadratic fit per view over
the pattern, so the cell's render noise averages out; fit residual 2 to 4 % for the cell probes,
0.2 % for the table and the surrogate), 90 views; power for the table's median.

| arm | power for 9.38 W/m², 405 nm | min / max over views | by height 75 / 100 / 125 / 150 / 175 mm | by tilt 0 / 10 / 24° | within a view, min / max: median (worst) |
|---|---|---|---|---|---|
| A, table | 6.86 W | 0.44 | 0.62 / 0.78 / 0.99 / 1.06 / 1.17 | 0.95 / 0.92 / 0.89 | 0.80 (0.49) |
| B56 | 327 W | 0.53 | 0.70 / 0.89 / 1.00 / 1.12 / 1.17 | 0.96 / 0.96 / 1.02 | 0.84 (0.61) |
| B90 | 30.0 W | 0.53 | 0.70 / 0.89 / 1.00 / 1.12 / 1.17 | 0.96 / 0.96 / 1.02 | 0.85 (0.61) |
| B95 | 17.7 W | 0.53 | as B90 | as B90 | 0.84 (0.61) |
| C90, white kit | 14.8 W | 0.73 | 0.82 / 0.94 / 1.00 / 1.05 / 1.07 | 0.97 / 0.96 / 1.00 | 0.95 (0.84) |
| D90, strips in view | 22.0 W | 0.53 | 0.70 / 0.90 / 1.00 / 1.12 / 1.17 | 0.96 / 0.96 / 1.02 | 0.85 (0.62) |
| F90, floor 0.10 | 125 W | 0.52 | 0.72 / 0.95 / 0.95 / 1.15 / 1.11 | 0.90 / 0.95 / 1.13 | 0.85 (0.73) |

(Height and tilt columns: mean over the views at that height or tilt, over the arm's median.)

**The radiosity of the empty cell** (`white_cell_radiosity`, 16³ patches) at the same points
and normals, 3 W in the strips:

| ρ | mean wall radiance, solve (cavity Φρ/(πA(1−ρ))) | empty cell E, median (min / max) | furnished render / empty solve, median (range) |
|---|---|---|---|
| 0.56 | 0.20258 (0.20256) W/(m²·sr) | 0.301 W/m² (0.94) | 0.285 (0.17 to 0.34) |
| 0.90 | 1.43255 (1.43239) | 3.855 (0.985) | 0.244 (0.15 to 0.29) |
| 0.95 | 3.02428 (3.02394) | 8.797 (0.992) | 0.180 (0.11 to 0.21) |
| 0.90, white kit | | 3.855 | 0.493 (0.38 to 0.53) |
| 0.90, strips in view | | 4.201 | 0.304 (0.19 to 0.36) |
| 0.90, floor 0.10 | 0.62591 | 0.412 (0.66) | 0.543 (0.45 to 0.58) |

- **The empty cell is uniform** (98.5 % min/max at ρ 0.9 over the views) and its walls follow
  the cavity's closed form to 1e-4. **The furnished cell is not**: what stands in it takes
  three quarters of the light at the target (ρ 0.9), more as the walls absorb less (0.285,
  0.244, 0.180 of the empty cell at ρ 0.56, 0.90, 0.95). Two parts: the dark robot, pedestal
  and housing absorb about as much as the walls do (fitted to the B90/B95 powers: 0.2 m² of
  black against the walls' A(1 − ρ) = 0.6 and 0.3 m²; the same fit misses ρ 0.56 by a factor
  of two, where the light reaches the target over fewer, specific bounces), and the **housing
  under the target** shades it: the target faces down, and the housing fills R²/(R² + h²) of
  its view, 0.62 at 75 mm and 0.37 at 125 mm. The height dependence is the table's, slightly flatter (1.67× from 75 to
  175 mm against 1.9×); a white housing flattens it to 1.30×.
- Tilt matters little in either light.

## The veil

Probe renders (noise-free, 16 bits, no blur): the target's irradiance (inks at 0.2, no cover)
and the veil alone (inks at 0, the cover kept), on the same 90 views. White and black are the
covered print's (Saunderson's transfer, G28.1) plus the veil. **Veil share**: the veil over the
white level. **Edge**: the glare criterion's tier-2 measure, the veil's change across one pitch
over the white level (central differences over ± pitch/2 along both target axes, samples a
quarter-pitch disc), maximum over the visible pattern; its threshold is 0.05. **Cause**: what the
mirror rays on the two sides of the largest change meet (traced against the scene's meshes and
walls). Contrast: white over black, unblurred.

| arm | veil share, median view (worst) | largest edge: median view, 90th pct, worst | views over 0.05 | its cause | contrast: median view (worst point) | Michelson, median (worst) |
|---|---|---|---|---|---|---|
| A, table | 0.008 (0.49) | 0.16, 0.42, 0.92 | 82 / 90 | the table's inner ramp (54 views), outer ramp (28) | 8.5 (1.22) | 0.79 (0.10) |
| B90 surrogate | 0.40 (0.58) | 0.79, 1.08, 1.59 | 86 / 90 | housing against floor (79) | 2.16 (1.41) | 0.37 (0.17) |
| B90 cell ¹ | 0.38 (0.56) | 0.79, 1.13, 1.71 | 90 / 90 | housing against floor (79) | 2.21 (1.39) | 0.38 (0.16) |
| C90 surrogate, white kit | 0.36 (0.50) | 0.43, 0.48, 0.55 | 88 / 90 | lens fronts on the housing (86) | 2.32 (1.46) | 0.40 (0.19) |
| C90 cell ¹ | 0.34 (0.47) | 0.53, 0.59, 0.67 | 90 / 90 | lens fronts on the housing (86) | 2.40 (1.47) | 0.41 (0.19) |
| D90 cell ¹, strips in view | 0.39 (0.56) | 0.73, 1.08, 1.54 | 90 / 90 | housing against floor (79) | 2.17 (1.41) | 0.37 (0.17) |
| B56 cell ¹ | 0.38 (0.54) | 0.81, 1.11, 1.61 | 90 / 90 | housing against floor (79) | 2.21 (1.40) | 0.38 (0.17) |
| B95 cell ¹ | 0.38 (0.57) | 0.76, 1.10, 1.73 | 90 / 90 | housing against floor (79) | 2.21 (1.40) | 0.38 (0.17) |
| F90 cell ¹, floor 0.10 | 0.18 (0.65) | 0.34, 0.93, 1.19 | 90 / 90 | lens fronts on the housing (44), the walls past the dark floor (40) | 3.67 (1.17) | 0.57 (0.08) |

¹ The full cell at 256 samples: its edge carries render noise (a second seed of B90 gives a
noise edge of 0.26 at the median view, 0.48 worst), so its edges are upper bounds; the
surrogate's are the cell's.

- **The cell's veil is not uniform: the housing makes an edge.** A level target in front of
  the upward-looking sensor mirrors, at the cover, the sensor itself and the floor round it.
  With the table, the mirror sees the dark centre (r < 90 mm) and, at the edges of the view,
  the table's ramps; in the cell it sees the housing (ρ 0.10) against a floor at ρ 0.9. A step
  from 0.10 to 0.9 in the mirror is sharper than the table's 100 mm ramp: the edge is 5 times
  the table's at the median view, and over the threshold in every view. The disc of the
  housing's mirror image is in the frames (see the figure paths at the end, not committed).
- **The veil's level is the cover's 4 % of a bright surround**: 0.38 of the white level against
  0.008, and the unblurred contrast is 2.2:1 against 8.5:1.
- **A white housing moves the edge, does not remove it**: the lens fronts (ρ 0.03) on a white
  housing are the new step (edge 0.43); the level is the same.
- **The wall's reflectance changes nothing in the veil** (B56, B90, B95 within 0.01 of
  share and of contrast): the veil is the surround's radiance over the light at the target,
  and both scale with the power.
- **A dark floor (F) halves the veil** (0.18) and raises the contrast to 3.7:1, but tilted
  views then mirror the bright walls past the floor's edge (worst view 0.65 of the white), and
  it needs 125 W (below).
- **Strips in view (D) change nothing at the target**: the target faces down and its mirror
  sees the floor and the housing, never the ceiling's strips. (A camera looking at a strip,
  flare in its lens, is not modelled; none of these cameras has a strip in its field.)

## Detection and calibration, six-camera sensor

Frames at 256 samples, the station record's method: 90 views, `detect --ringgrid-centers
photometric`, `calibrate --cover-model auto` (`rig_handeye`). One realisation per arm. Centre
error against the truth over all detected markers; white and black: the 90th and 10th
percentile inside the detected markers (blurred), median over views; Michelson from them.

| arm | whole markers found | lost views | gross | centre bias (u, v) | σ | P95 | white / black | Michelson, median (worst view) | reprojection | hand-eye |
|---|---|---|---|---|---|---|---|---|---|---|
| A, table (record: 80.4 %, 25/90, 0.08 px) | 80.4 % | 24/90 | 0 | (−0.00, −0.00) px | 0.081 px | 0.21 px | 80 / 21 DN | 0.61 (0.18) | 0.062 px | 0.010° / 0.07 mm |
| B, cell (surrogate) | 80.3 % | 25/90 | 0 | (−0.00, −0.01) | 0.093 | 0.26 | 108 / 29 | 0.54 (0.20) | 0.064 | 0.017° / 0.07 mm |
| C, cell, white kit | 82.2 % | 21/90 | 0 | (−0.00, −0.01) | 0.090 | 0.24 | 104 / 49 | 0.38 (0.22) | 0.066 | 0.019° / 0.07 mm |
| EA, table, anti-glare (record: 79.8 %, 0.11 px, 96/45) | 79.6 % | 28/90 | 0 | (+0.00, **+0.06**) | 0.106 | 0.30 | 96 / 45 | 0.43 (0.21) | 0.069 | 0.015° / 0.07 mm |
| EB, cell, anti-glare | 82.0 % | 24/90 | 0 | (+0.00, **+0.06**) | 0.103 | 0.29 | 109 / 51 | 0.38 (0.21) | 0.061 | 0.009° / 0.08 mm |
| Ag, table, 525 nm | 83.7 % | 21/90 | 0 | (−0.00, −0.00) | 0.075 | 0.20 | 71 / 14 | 0.68 (0.28) | 0.052 | 0.006° / 0.11 mm |
| Bg, cell, 525 nm | 83.5 % | 18/90 | 0 | (−0.00, −0.01) | 0.079 | 0.22 | 80 / 22 | 0.62 (0.35) | 0.054 | 0.013° / 0.12 mm |

The cell's arms are the surrogate's (above; its check against the full cell is the 30-view
table there). D (strips in view) is not rendered as frames: its light at the target is B's
times a constant (0.9 %) and its veil is B's (next section), so its frames would be B's.

By height (whole markers found):

| arm | 75 mm | 100 mm | 125 mm | 150 mm | 175 mm |
|---|---|---|---|---|---|
| A | 94 % | 79 % | 95 % | 82 % | 71 % |
| B | 93 % | 90 % | 92 % | 79 % | 71 % |
| C | 95 % | 92 % | 95 % | 82 % | 71 % |
| Ag (525) | 96 % | 90 % | 95 % | 82 % | 75 % |
| Bg (525) | 94 % | 94 % | 95 % | 81 % | 74 % |

- **No arm is better on the whole.** The cell finds 80.3 % against 80.4 %; it gains at 100 mm,
  where the table's inner ramp crosses the views (79 → 90 %), and loses a little at 125 and
  150 mm, where its housing edge does. Its centre σ is 0.09 against 0.08 px and its hand-eye
  rotation 0.017° against 0.010° (one realisation each: differences of this size between two
  seeds of one arm are expected; the record's repeat of A reproduces 80.4 % and 0.08 px).
- The losses that remain are the sensor's own (175 mm, the pitch at 30 px; the station
  record's finding) and do not depend on the light.
- **Anti-glare: no gain in either light**, and the +0.06 px v bias the station record found on
  the table returns in the cell.
- **At 525 nm both lights do better** (83.5 to 83.7 %, σ 0.075 to 0.079 px): the ink's white
  is brighter against the same Fresnel veil. The difference between them is again nil.

## The other sensors (reduced)

The station record's representative sets, each sensor in its own range, the same cell at the
same power as for the six-camera sensor (one light for all, as the table is): the three-camera
rig 19 poses (57 views, 100 to 300 mm), the long-range ring 15 poses (90 views, 175 to
275 mm). Arms A, B (surrogate) and C only; no probes, no laser frames.

| sensor, arm | whole markers found | lost views | centre bias (u, v) | σ | white / black | saturated, mean (worst view) | reprojection | hand-eye |
|---|---|---|---|---|---|---|---|---|
| three-camera, A (record: 96.5 %, 0.07 px) | 96.5 % | 0/48 | (−0.00, −0.00) px | 0.068 px | 115 / 29 DN | 0.6 % (5 %) | 0.031 px | 0.008° / 0.20 mm |
| three-camera, B | 96.5 % | 0/48 | (−0.01, −0.00) | 0.069 | 160 / 73 | **17 % (47 %)** | 0.028 | 0.005° / 0.23 mm |
| three-camera, C | 97.5 % | 0/48 | (−0.01, −0.00) | 0.068 | 132 / 58 | **23 % (47 %)** | 0.026 | 0.005° / 0.24 mm |
| long-range, A (record: 97.9 %, 0.04 px) | 98.0 % | 0/90 | (−0.00, +0.00) | 0.044 | 113 / 34 | 0 % | 0.049 | 0.002° / 0.05 mm |
| long-range, B | 97.1 % | 0/90 | (−0.00, +0.00) | 0.047 | 128 / 51 | 0.2 % (3 %) | 0.047 | 0.004° / 0.08 mm |
| long-range, C | 98.0 % | 0/90 | (−0.00, +0.00) | 0.042 | 116 / 54 | 0.2 % (3 %) | 0.045 | 0.002° / 0.05 mm |

- **Both sensors calibrate in the cell as under the table**: within 1 % of the markers and
  0.003 px of σ.
- **The three-camera rig's frames saturate in the cell**: its wider field sees past the reader,
  and what it sees there is the lit cell (walls, robot) instead of the dark room: 7 % of the
  pixels at 150 mm, 29 to 36 % at 250 to 300 mm (A: 1 %). The pattern itself is not clipped
  (white 157 to 169 DN), so detection does not suffer here, but the rig's exposure would have
  to be set for the background, not the target. The target's white rises with height in the
  cell (118 DN at 100 mm to 169 at 300 mm); under the table it goes from 68 to 162 DN and back.

## Laser frames

Five level poses (75 to 175 mm), each camera with its own laser (40 mW, the station record's),
90 µs at gain 4, the light left on; 30 frames per arm. Background: the mean of the frame away
from the stripe, above the black level; stripe: per column the peak above the frame's median.

| arm | background, median (worst frame) | stripe peak, median (10th to 90th pct) | columns saturated |
|---|---|---|---|
| A, table | 0.80 (1.61) DN of 255 | 90 DN (22 to 221) | 799 of 21 016 |
| B, cell | 0.95 (1.57) DN | 90 DN (21 to 221) | 811 of 21 090 |
| C, cell, white kit | 1.27 (1.55) DN | 89 DN (21 to 221) | 814 of 21 132 |

- **Laser frames are dark in every light**: the light adds 1 DN of 255, 1 % of the stripe's
  peak; 90 µs × 4 against 20 ms × 1 is 1.8 % of the target frame's level, and the white kit's
  veil (black 49 DN) gives the most. (The saturated columns are the 75 mm views'; the station
  record's poses gave a median of 74 DN.)

## The power, at 405 and 525 nm

Optical watts emitted for the six-camera set's median target irradiance equal to the table's.
At 405 nm rendered; at 525 nm the same walls' 405 nm power times 0.238 (the scale the table's
525 nm render confirms: the ink's white signal equal, the frame's white 71 against 80 DN since
the table's veil scales with it), and where the material's 525 nm reflectance differs, from the
rendered arm with that reflectance.

| light | 405 nm | 525 nm |
|---|---|---|
| the soft table | **6.86 W** | **1.63 W** (rendered) |
| cell, TiO₂ paint (0.56 at 405, 0.90 at 525) | 327 W | 7.1 W |
| cell, BaSO₄ (0.92 / 0.96) | about 30 W (B90: 30.0 W) | about 4.2 W (as B95) |
| cell, sintered PTFE (0.955 / 0.98) | about 18 W (B95: 17.7 W) | about 2.5 W ³ |
| cell, ρ 0.90, white kit | 14.8 W | 3.5 W |
| cell, ρ 0.90, strips in view | 22.0 W | 5.2 W |
| cell, ρ 0.90, floor 0.10 | 125 W | 30 W |

³ Not rendered: the absorber fit above (walls A(1 − ρ) plus 0.2 m² of furniture, from B90 and
B95) extrapolated to ρ 0.98: 0.37 of B90's power.

- **The cell costs 2.6× (PTFE) to 4.4× (BaSO₄) the table's power at 405 nm, and 48× with white
  paint**; with a white housing and robot it halves. At 525 nm the ordinary paint works (7 W)
  and PTFE needs 1.5× the table.
- An empty cell at ρ 0.9 would need 7.3 W, the table's power: the cavity itself is efficient.
  What stands in it, the dark robot and the housing under the target, takes three quarters of
  the light; the table puts its light where the target is and the housing is not.

## Hand checks against closed forms

| check | closed form | rendered or solved | agreement |
|---|---|---|---|
| cavity wall radiance Φρ/(πA(1 − ρ)), 3 W, ρ 0.56 / 0.90 / 0.95 | 0.20256 / 1.43239 / 3.02394 W/(m²·sr) | radiosity 0.20258 / 1.43255 / 3.02428 | 1e-4 (rendered against the solve: G28.2) |
| Fresnel veil R(θ)·L at the cover (n 1.52), uniform world L = 1 | R(0) = 0.0426, R(30°) = 0.0440 | surrogate veil where the mirror sees the world: 0.0435 median (0.043 to 0.048) | within 2 % |
| contrast under a uniform surround, 405 nm | (0.2·0.427 + 0.0426) / (0.025·0.381 + 0.0426) = **2.46:1** with E = πL; 2.0:1 with the housing's shading (E = 0.65 πL) | 2.16 (surrogate), 2.21 (cell) median view | between the two, as the views mix |
| the brief's 3.6:1 | (0.2 + 0.04) / (0.025 + 0.04) = 3.7: leaves out the cover's transfer of the ink (0.43 and 0.38) | | an overestimate |
| contrast at 525 nm | (0.42·0.504 + 0.0426) / (0.028·0.381 + 0.0426) = 4.8:1; 3.6:1 with shading | not probed; frames (blurred, inside the markers): Michelson 0.62 against 0.54 at 405 nm | better, as predicted |
| laser background | 90 µs × 4 / 20 ms = 1.8 % of the white level: 1.9 DN at 108 DN | 0.95 DN (the frame's mean, pattern included) | consistent |

Where a closed form and the solve part: the empty cell's irradiance at the target (3.86 W/m²
at ρ 0.9) is 0.86 of π times the cavity's mean radiance (4.50). The mean includes the bright
bands of wall next to the strips; the floor's centre, which a target facing down mostly sees,
is 0.89 of the mean (G28.2: 8.04 against 9.00). The power fit (above) is a fit, not a check:
it misses ρ 0.56 by a factor of two.

## The box

- **The 1 m cell fits**: the captures and the moves between them keep 142 mm or more from
  every wall and 215 mm from the ceiling, for all three pose sets. **The scenario's start pose
  does not**: the approach from it comes within 1 to 6 mm of one wall, so the robot's home
  must be inside the cell (a home pose, not a size problem). The FR5 is about 1 m tall
  stretched up: a 1 m cell does not allow it upright.
- **The smallest box that works**, from the robot's and the reader's extent over the pose sets
  (0.65 × 0.39 × 0.64 m above the pupils' plane, the pedestal and the sensor below it), with
  50 mm of clearance and the coves' 90 mm: about 0.95 × 0.7 × 0.95 m (inferred, not rendered).
  The light is then the same cavity with less area: with the fit above (A(1 − ρ) plus 0.2 m²)
  about 0.8 of the 1 m cell's power at ρ 0.9.

## Findings

1. **On renders, the cell neither helps nor hurts detection or calibration** of any sensor:
   six-camera 80.3 % against 80.4 % of whole markers (σ 0.09 against 0.08 px), three-camera
   96.5 % against 96.5 %, long-range 97.1 % against 98.0 %; with a white kit 82.2, 97.5 and
   98.0 %. The six-camera sensor's limits are its own optics at 175 mm, as the station
   record found.
2. **The premise fails: the cell's veil is neither low nor uniform.** A covered target in a
   bright surround reflects 4 % of it at every point (veil 0.38 of the white level at 405 nm,
   contrast 2.2:1), and the sensor's housing, right where the target's mirror looks, makes a
   sharp edge in it (0.79, five times the table's). Making the housing white moves the edge to
   the lens fronts; covering the floor black removes the veil but takes the light (125 W).
3. **The table is the cell with its luminous surface where the mirror does not look**: the
   target faces down, it gets its light from below, and the table lights it from outside the
   cone its cover mirrors into the cameras (the dark centre). The cell lights that cone too.
4. **Power**: 2.6× (PTFE) to 4.4× (BaSO₄) the table at 405 nm; white TiO₂ paint is unusable at
   405 nm (48×), adequate at 525 nm.
5. **Laser frames stay dark** (1 DN) in every light.
6. **Size**: a 1 m cell is wider than the table's 0.7 m ring and encloses the robot; the table
   is the smaller light.

## Limits

- Renders: detection numbers say nothing about the real images; the differences between arms
  are the result, and each arm is one realisation (one seed).
- The cell's frames are the uniform surrogate's, checked against the full cell on irradiance
  (0.9 %), veil (median ratios within 1 %), frame levels (within 1 to 3 %) and detection on 30
  views (80.3 % against 78.4 %, the full cell's own render noise making the difference); the
  calibration of the full cell was not possible on its 5 poses.
- Reflectances of the walls, the robot, the housing and the pedestal are assumptions; the
  housing's shape is a cylinder sized to the cameras, the real one is not modelled. The veil's
  edge depends on it.
- Laser scatter at the cover's top face (the station record's model, not the ink layer); laser
  power 40 mW as there.
- No lens flare from a strip seen directly; no polarisation; the strips' spectrum is a line.
- 525 nm: calib-light's ink reflectances there are assumptions; calib-light's report says the
  two real rigs carry 405 nm band-pass filters, in which case 525 nm light does not reach them.
- The other sensors: the representative sets only (as the six-camera's), arms A, B and C, no
  probes, no laser frames (the long-range ring's 360 µs laser frames are not rendered).

## Recommendation

**Keep the soft light table for the six-camera sensor; do not build the white cell for the
mirror problem.** The deciding numbers: the cell finds 80.3 % of the markers against 80.4 %
with centre σ 0.09 against 0.08 px, needs 30 W (BaSO₄) or 18 W (PTFE) at 405 nm against
6.9 W, and its veil carries a sharper edge (0.79 against 0.16) at 0.38 of the white level
against 0.01. How sure: **fairly sure on the direction** — the edge and the veil's level
follow from Fresnel and the geometry (checked to 2 %), the power from the radiosity and the
renders; **not sure of the detection tie** to better than a few percent of markers, which is a
single realisation and renders, not real images.

What would change it: a cell is worth having for other reasons (a closed station, no room
light, safety): then put a **dark disc on the floor around the sensor**, sized to the target's
mirror cone (about r 250 mm at 175 mm and 24°), so the cover mirrors black, and keep the rest
white — that is the table's geometry again, and its power (not rendered).

**The white kit is the variant that is not settled** (arm C). Its edge is larger than the
table's at the median view (0.43 against 0.16) but bounded: 0.48 at the 90th percentile and
0.55 at the worst view, against the table's 0.42 and 0.92, and it finds the most markers of the
405 nm arms (82.2 %) at 14.8 W. If the table's worst views are what hurts on real images, a
white surround with a white housing trades them for a contrast of 2.3:1 everywhere. Renders
do not decide this; the experiment below does.

**The smallest real experiment**: one pose, two pages, three surrounds. Put the reader level at
100 mm over the six-camera sensor and show a full black page and a full white page (the
reader is a display), each under (a) the table, (b) the table off and a sheet of white foam
board or PTFE film laid on the floor round the sensor, lit from the side by any lamp, and (c)
as (b) with black velvet over the foam board within 250 mm of the axis. Six frames per camera.
The black page's level over the white page's is the veil's contrast without blur or the
detector: the renders predict about 0.12 under the table, 0.45 with the white surround (a
dark disc, the housing's mirror image, in the black page), and with the velvet a level near the
table's. If (b) reads near 0.12, the Fresnel veil is weaker on the real cover than modelled
and this recommendation should be revisited.

## Measured and inferred

- **Measured (rendered or solved)**: irradiance and its uniformity per arm; the radiosity at
  the same points; the veil, its edge and cause, the contrast (probes); detection, centre error,
  calibration (six-camera: A, B, C, both anti-glare arms, both 525 nm arms; the other two
  sensors: A, B, C); laser background
  (A, B, C); render noise and timing; the surrogate's agreement with the full cell; powers at
  405 nm for ρ 0.56, 0.90, 0.95, the white kit, strips in view, a dark floor; the table's
  525 nm power and detection.
- **Inferred**: the cell's 525 nm powers (×0.238 of a rendered 405 nm arm); PTFE at 525 nm
  (absorber fit); the smallest box and its power; the dark disc; the wall materials'
  reflectances (calib-light's curves); the real experiment's ratios.
