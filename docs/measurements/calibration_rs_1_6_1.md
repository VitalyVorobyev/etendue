# calibration-rs 1.6.1: detector stack and gate re-runs

## The change

| Dependency | From | To | Source |
|---|---|---|---|
| `vision-calibration-*` | =1.5.0 | **=1.6.1** | crates.io |
| `vision-geometry` (transitive, through calibration-rs) | 1.5.0 | 1.6.1 | crates.io |
| `calib-targets` | =0.18.0 | **=0.18.2** | crates.io |
| `projective-grid` (transitive) | 0.15.0 | 0.15.1 | crates.io |
| `ringgrid` | =0.19.3 | **=0.20.4** | crates.io |
| `radsym` (transitive, through ringgrid) | 0.4.4 | 0.8.1 | crates.io |
| `chess-corners` | =2.1.1 | **=2.2.1** | crates.io |
| `@vitavision/chess-corners` (studio) | 2.1.0 | 2.2.1 | npm |
| `vision-calibration` wheel | 1.5.0 | 1.6.1 | PyPI, used by `tools/closed-loop` |

calibration-rs asks for its detectors by minimum version, so etendue's exact pins hold it to the
newest ones. What moves a corner or a centre:

- **chess-corners 2.2** fits the saddle point to the input image also where the corners were found
  on an upscaled copy, and its Radon preset gained a saddle-point fit after the response peak.
- **ringgrid 0.20.1 and 0.20.2** fit an ellipse centre from both rims together and correct the
  photometric fit for blur that runs from one edge into the next. 0.20.3 moves to radsym 0.8, and
  nothing here changes with it. **0.20.4** reads a plain board's origin dots more reliably and no
  longer gives a ring the board position of its neighbour.

calibration-rs 1.6.0 with chess-corners 2.2 passes both of its changes on: PuzzleBoard corners come
from a window twice as wide as documented, and Radon corners from the new fit. 1.6.1 gives both the
corners they had with chess-corners 2.1, so etendue goes from 1.5.0 to 1.6.1. The tables keep a
column for 1.6.0 to show what the correction does.

## What changed for etendue

- **ringgrid 0.20's API**: the cargo feature `std` is `fs`, `max_marker_id()` is an `Option` (a
  plain grid has none) and `MarkerCoding` may grow. etendue paints its own prints, so ringgrid's
  new page layout does not concern it.
- **etendue's own Radon pass** (marker board, PuzzlePole, ChArUco with a wide border) takes the
  preset without its refiner, as calibration-rs does; the test
  `the_radon_locator_matches_calibration_rs_s` compares the two.
- **G4.2 and G4.3** run Radon without that refiner too, so that they still compare its two peak fits.
- **Runs kept with 1.5.0** must be calibrated again (the detection cache is keyed by the release).
- **Schemas.** None moves.

## When and where

- Measured 2026-12-25 on an Apple M4 Pro, macOS 27.3, with rustc 1.95.0, bun 1.4.2 and Blender
  5.2.2. Other programs were running.
- Compared with `main` at `9c896fa` (calibration-rs 1.5.0), built in the same checkout.
- The renders are G4.4's scenes (`g4_4_targets.md`): 48 views a kind, 40 of the pole, 16 samples,
  each version on the same images. Added to them: three ring grids (outer diameter about 22 and
  44 px, and a plain one), a PuzzleBoard with smaller squares, copies whose light falls to a
  quarter across the image (*graded*), and copies with Gaussian noise of 1.5 and 5 grey levels.

## Reports, 1.5.0 against 1.6.1

`etendue calibrate` on the seven examples' ground truth, exact and then with 0.5 px noise (seed 3,
2 trials): all 14 reports are byte-identical, and so is the ground truth. PASS, same.

## Detection on renders

RMS / largest error against the exact projection, px. No version mislabels a point.

**Ring grids** (the only detections that move from 1.5.0 to 1.6.1):

| Scene | Centres | 1.5.0 | 1.6.1 | Rings |
|---|---|---|---|---|
| coded, 22 px | ellipse | 0.0571 / 0.2661 | **0.0050 / 0.0209** | 10534 → 10535 |
| coded, 22 px | photometric | 0.0037 / 0.0124 | 0.0037 / 0.0121 | 10529 → 10531 |
| coded, 44 px | ellipse | 0.0450 / 0.2612 | **0.0051 / 0.0140** | 4498 → 4497 |
| coded, 44 px | photometric | 0.0060 / 0.0153 | 0.0059 / 0.0153 | 4497 → 4496 |
| plain | ellipse | 0.0445 / 0.1451 | **0.0048 / 0.0157** | 4783 → 4783 |
| plain | photometric | 0.0054 / 0.0136 | 0.0054 / 0.0135 | 4784 → 4784 |
| under a cover (`ringgrid_cover_ur5e`) | ellipse | 0.0640 / 0.1812 | **0.0139 / 0.0920** | 697 → 698 |
| under a cover | photometric | 0.0054 / 0.0223 | 0.0055 / 0.0224 | 699 → 699 (1 unmatched in both) |

**Labels and lost boards**, on CPU-rendered boards of 17 rows and up to 20 rings a row: rings of 12
to 28 px, tilts to 0.6 rad, any roll, the board partly outside the image, ellipse centres. 500 poses
of each plain board and 120 of the coded one, each at three blurs. A label is wrong where the ring's
nearest true position is another ring's.

| Board | Blur σ, px | Views labelled, 1.5.0 → 1.6.1 | Rings | RMS, px |
|---|---|---|---|---|
| plain, hexagonal | 0.7 | 500 → 500 of 500 | 107627 → 107652 | 0.0678 → 0.0082 |
| plain, hexagonal | 1.5 | 500 → 500 of 500 | 108077 → 108132 | 0.0833 → 0.0092 |
| plain, hexagonal | 3 | 500 → 500 of 500 | 103319 → 103308 | 0.1359 → 0.0317 |
| plain, square | 0.7 | 307 → 500 of 500 | 83623 → 139674 | 0.0681 → 0.0081 |
| plain, square | 1.5 | 306 → 500 of 500 | 82944 → 139805 | 0.0874 → 0.0103 |
| plain, square | 3 | 319 → 459 of 500 | 84683 → 126848 | 0.1531 → 0.0393 |
| coded, hexagonal | 0.7 | 120 → 120 of 120 | 26710 → 26735 | 0.0647 → 0.0087 |
| coded, hexagonal | 1.5 | 115 → 115 of 120 | 25124 → 25116 | 0.1147 → 0.0120 |
| coded, hexagonal | 3 | 51 → 51 of 120 | 9881 → 9890 | 0.1722 → 0.0548 |

No label is wrong in either version. 1.5.0 has three rings more than 1.5 px from any true one, 1.6.1
none. 1.6.1 labels every view that 1.5.0 labels. No example or library target is a plain
ring grid.

**Photometric centres on images without blur.** On a CPU-rendered board with perfectly sharp edges
the photometric fit converges for about a third of the rings, and which ones is chance: the facing
view of `detect_targets` has 18 of 45 where it had 19. Over 60 such views 1.6.1 finds 969 of 2700
rings where 1.5.0 found 851 (256 lost, 374 gained), at the same RMS (0.0067 and 0.0066 px). With a
blur of σ 0.7 px both find all 2700, at 0.0045 and 0.0046 px.

**Boards of squares** (each cell: all corners found, except as noted):

| Scene | Setting | 1.5.0 | 1.6.0 | 1.6.1 |
|---|---|---|---|---|
| ChArUco | `radon_locator` (default) | 0.0581 / 0.1374 | 0.0095 / 0.0288 | as 1.5.0 |
| ChArUco | `saddle_point` | 0.0122 / 0.1657 | as 1.5.0 | as 1.5.0 |
| ChArUco | `chess` | 0.1352 / 0.3165 | as 1.5.0 | as 1.5.0 |
| marker board | default | 0.0580 / 0.1374 | 0.0095 / 0.0288 | as 1.5.0 |
| PuzzlePole | default | 0.0591 / 0.8542 | 0.0204 / 0.0775 | as 1.5.0 |
| PuzzleBoard | default | 0.0111 / 0.0353 | 0.0079 / 0.0269 | as 1.5.0 |
| PuzzleBoard, noise 1.5 | default | 0.0148 / 0.0423 | 0.0138 / 0.0395 | as 1.5.0 |
| PuzzleBoard, noise 5 | default | 0.0340 / 0.1124 | 0.0379 / 0.1199 | as 1.5.0 |
| PuzzleBoard, graded | default | 0.0123 / 0.0387 | 0.0187 / 0.0591 | as 1.5.0 |
| PuzzleBoard, graded, noise 1.5 | default | 0.0214 / 0.0783 | 0.0279 / 0.1260 | as 1.5.0 |
| PuzzleBoard, graded, noise 5 | default | 0.0578 / 0.2473 | 0.0672 / 0.3001 | as 1.5.0 |

- *As 1.5.0* is bit-identical, corner by corner.
- At noise 5 the PuzzleBoard loses 4 of 4752 corners (graded: 100, one view of 48 with none), 8
  points (4) match no corner and 14 labels (9) name none of the board's. The board with smaller squares behaves alike.
- **1.6.0's Radon corners are closer on these renders, and `saddle_point` is close behind** (0.012
  against 0.058 px for ChArUco). Real images say the opposite: on a six-camera rig the calibration
  reprojects at 0.522 px with the locator and at 0.817 px with the saddle point. The default stays
  the locator; `--corners saddle_point` is the more accurate setting on synthetic images.

## Gates

| Gate | 1.5.0 | 1.6.1 | Result |
|---|---|---|---|
| G4.2 corner bias (chess-corners directly) | Radon at s = 4: 0.0313 px | the same table, byte for byte | baseline kept (0.032 + 0.005 px) |
| G4.4 detection per kind | the tables above | the tables above | characterisation; every view found, no label wrong |
| G0.1 wasm parity | 314 051 values bit for bit | 314 051 values bit for bit | PASS |
| G2.1 wasm size (gzip) | 1 049 747 B | 1 049 754 B (limit 1 572 864) | PASS |
| G13.1 native rows = the wheel's | max \|Δ\| 2.222e-13 (closed loop, 25 rows), 1.621e-13 (one camera, 14 rows), 5.621e-13 (laser, 29 rows) | the same | PASS |
| G5.1, G5.3, G5.3b closed loops | PASS | PASS (the examples' reports above) | PASS |
| R1 `kuka_1` | 30 / 30, mean 0.1237 px, rms 0.0976 px, verdict pass | the same; 0 of 230 781 numbers differ from `vcal` 1.6.1 | PASS |
| R1 `DS8` | 33 / 42, mean 0.2024 px, rms 0.1880 px, verdict warn | the same; 0 of 219 725 differ | PASS |
| T1 exact | worst gated row `DS8` hand-eye translation 3.6e-5 mm | 3.6e-5 mm, the same row | PASS |
| T1 scatter, gated std / σ | `kuka_1` 0.94–1.10, `DS8` 0.91–1.07 (200 trials) | `kuka_1` 0.94–1.10, `DS8` 0.91–1.07 (200 trials) | PASS (bar 0.85–1.15) |
| T2 (characterisation) | variance factors 3.18 and 52.98 | 3.18 and 52.98 | no gate |

R1, T1 and T2 ran on `6105807`, the commit of 0.5.0, with `vcal` 1.6.1 from crates.io. `kuka_1` and
`DS8` are calibration-rs's public samples, and both show chessboards.

## Not run

- **A real ring grid.** The new ellipse centres can move its detections; R1's datasets have none.
- G4.3 (its browser test is ported), the other gates that need Blender (P5-1b, G24.x, G25.x,
  G27.2), those on private images (G24.4, G24.5, G25.5), P1 and G20e.

## Procedure

```bash
etendue gt examples/<e>/scene.json examples/<e>/scenario.json -o ds/<e>                   # the examples, each build
etendue calibrate ds/<e> -o <v>/<e>.exact.json
etendue calibrate ds/<e> --noise noise3.json --trials 2 -o <v>/<e>.noise.json              # {"pixel_sigma_px": 0.5, "seed": 3}
etendue render <scene> <scenario> -o ds/<k> --supersample 4 --samples 16 \
  --sensor examples/closed_loop_ur5e/sensor_linear.json                                    # G4.4's scenes, once
etendue detect ds/<k> [--corners <c>] [--ringgrid-centers photometric]                     # each build, same images
etendue measure g4-2                                                                       # G4.2
uv run --locked --project tools/closed-loop tools/closed-loop/parity.py <v>/<e>.exact.json ds/<e>     # G13.1
node crates/etendue-wasm/scripts/build-npm.mjs
node crates/etendue-wasm/tests/node/g01_parity.mjs > target/g01.json
cargo run -p etendue-wasm --example g01_verify -- target/g01.json                                     # G0.1
gzip -9c crates/etendue-wasm/pkg/etendue_wasm_bg.wasm | wc -c                                         # G2.1
```
