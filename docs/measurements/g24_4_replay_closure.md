# G24.4: replay closure, a real cell rebuilt, lit and calibrated

- **Gate G24.4** (P24d), set before measuring: `etendue real replay` of a real calibration with
  no cover and a noise-free linear sensor recovers its truth (the real calibration): the
  replay's reprojection RMS (Euclidean, `√(Σ(du² + dv²)/n)`) **≤ 0.1 px**, its hand-eye
  **≤ 0.1 mm and ≤ 0.01°** from the truth's.
- **Result: PASS on `kuka_1` and the six-camera tilted rig; FAIL on the three-camera rig (both
  of its targets); not measurable on the coded six-camera dataset.**

  | Dataset | Views × cameras | Reprojection RMS | Hand-eye | |
  |---|---|---|---|---|
  | `kuka_1` (public, eye-in-hand, chessboard) | 30 × 1 | 0.0977 px | 0.0871 mm, 0.0017° | PASS |
  | six-camera tilted rig, plain ring grid (eye-to-hand) | 19 × 6 | 0.0192 px | 0.0530 mm, 0.0045° | PASS |
  | three-camera rig, large rings (eye-to-hand) | 8 × 3 | 0.0177 px | **0.293 mm**, 0.0081° | FAIL |
  | three-camera rig, small rings (same cell, second target) | 8 × 3 | 0.0195 px | 0.0594 mm, **0.0181°** | FAIL |
  | six-camera tilted rig, coded ring grid | — | — | — | not measurable |

  The three-camera rig fails on the hand-eye, not on the reprojection. Its detections are off
  their true pixels by a systematic 0.08 px (large rings) or 0.04 px (small), which eight views
  cannot average out (note 2). The coded six-camera dataset has no truth to replay. calibration-rs
  1.1.0 does not converge on it: the reprojection RMS is about 4e20 px with `vcal run` (same
  manifest, configuration and device spec) as with `etendue real calibrate` (note 3).
- Measured: 2026-12-12, on etendue commit `33ff66d` (branch `p24d/real-replay`, rebased on
  `11661bf`), calibration-rs 1.1.0, Blender 5.2.2 (Cycles, Metal, Apple M4 Pro), 256 samples per
  pixel, a debug build (dependencies at `opt-level = 2`).

## Procedure

```bash
etendue real calibrate kuka_1 -o runs/kuka_1                                  # public; vcal sample fetch kuka_1
etendue real replay runs/kuka_1 --cell examples/cell_closure.json -o replay/kuka_1
# the private rigs: ids, manifests and calibration-rs configuration changes in the git-ignored local/
etendue real calibrate <rig> --config <changes> -o runs/<rig>
etendue real replay runs/<rig> --cell examples/cell_closure.json -o replay/<rig>
```

`replay_report.json`'s `closure` holds the check. The cell, `examples/cell_closure.json`:
- **light:** an ambient white environment of 1 W/(m²·sr), table dark (power 0, placed at the
  rig), so no geometry is assumed about where a real table would stand;
- **target:** matte, white 0.8, black 0.04, no specular, no cover; the manifest's board where
  calibration-rs's target frame puts it;
- **sensor:** 6.9 µm, f/8, focused at the median target depth, noise off (each pixel its mean
  electrons, 8-bit), automatic exposure filling 95 % of the well.

The private manifests are calibration-rs's bench entries, the images and poses where they lie.
Their configuration changes are the bench's (eye-to-hand; pinhole, Brown–Conrady 5 with `k3`, `p1`,
`p2` fixed; a Scheimpflug sensor and a stated 1.5 mm cover on the six-camera rig, which the replay
replaces with no cover). The real runs:

| Dataset | Real reprojection RMS | Points | Note |
|---|---|---|---|
| `kuka_1` | 0.152 px | 14 280 | |
| six-camera, plain | 0.119 px | 25 880 | calibration-rs's verdict: the final solve stopped on its iteration budget |
| three-camera, large rings | 0.098 px | 1 241 | |
| three-camera, small rings | 0.101 px | 2 945 | |

## Results

Errors of the replay's calibration against its truth (estimate − truth; the worst camera):

| | `kuka_1` | six-camera | three-camera, large | three-camera, small |
|---|---|---|---|---|
| reprojection RMS (per axis) | 0.0977 (0.0691) px | 0.0192 (0.0136) px | 0.0177 (0.0125) px | 0.0195 (0.0138) px |
| features detected / expected | 14 280 / 14 280 | 57 780 / 77 013 | 1 239 / 1 462 | 2 963 / 3 360 |
| detections against true pixels, RMS | 0.098 px | 0.024–0.025 px | 0.082–0.089 px | 0.042–0.046 px |
| `fx`, `fy` | 0.126 px | 0.145 px | 0.817 px | 0.418 px |
| `cx`, `cy` | 0.103 px | 0.261 px | 0.354 px | 0.218 px |
| `k1`, `k2` | 5.4e-4 | 2.2e-3 | 2.6e-3 | 2.3e-3 |
| tilt | — | 0.0043° | — | — |
| camera in the rig | — | 0.015°, 0.024 mm | 0.013°, 0.091 mm | 0.026°, 0.041 mm |
| hand-eye | 0.0017°, 0.087 mm | 0.0045°, 0.053 mm | 0.0081°, 0.293 mm | 0.0181°, 0.059 mm |
| target pose | 0.0013°, 0.006 mm | 0.0003°, 0.003 mm | 0.0015°, 0.018 mm | 0.0009°, 0.009 mm |

Images: no pixel saturated. Paper 96–171 DN, ink 4.6–8.5 DN, Michelson contrast 0.90–0.91
(the paper is lit by the environment only, the exposure set by the brighter background).

## Characterisation: the six-camera rig over the light table (no gate)

The six-camera tilted rig (plain ring grid, its real run above) replayed in
`examples/cell_table.json`: the 125/350 mm light table at 2 W, `placement: auto`, the E-Ink
surface at 405 nm (white 0.20, black 0.025, a specular interface of n = 1.57 with a 15° lobe),
f/4, sensor noise on, 256 samples. Then the same under a 1.6 mm clear cover of n = 1.5
(`examples/cell_table_cover.json`), calibrated with the cover stated (`--cover-model stated`)
and ignored (`--cover-model none`). Measured on commit `33ff66d` (no cover) and `748cefd`
(cover: the replay reports a calibration that fails).

**The station.** The rig's six cameras sit on a 66 mm circle about the mean axis, each tilted
22.3–22.7° from it, inside the 125 mm hole: they look up through it. The target's centre is
112 / 147 / 157 mm (min / median / max) above the table, its lowest point 88 mm, its largest
tilt from the table 20.5°. No view's target reaches the table.

The images under the cover are the same for both cover models (the render is seeded); only the
calibration differs, and it fails before the cover enters it.

| | no cover | under the cover (stated or ignored) |
|---|---|---|
| exposure | 31–32 ms | 43–45 ms |
| paper / ink (DN), Michelson | 135–141 / 36–39, 0.57–0.59 | 100–107 / 27–32, 0.54–0.57 |
| features detected / expected | 57 949 / 77 013 | 55 425 / 76 427 |
| detections against true pixels | 0.025–0.026 px | 0.058–0.060 px; one camera 4.2 px |
| reprojection RMS | 0.020 px | — |
| hand-eye | 0.0045°, 0.050 mm | — |
| `fx`, `fy` / `cx`, `cy` (worst) | 0.15 / 0.26 px | — |
| calibration | converges | **fails**: Zhang's initialisation finds no camera that fits the 15 views left |

- **Without a cover** the table lights the E-Ink evenly enough. The specular interface lifts the
  ink to a quarter of the paper (Michelson 0.57, against 0.91 for the matte closure cell), yet the
  detector and the calibration do as well as in the closure (0.025 px; hand-eye 0.050 mm,
  0.0045°) with sensor noise on.
- **Under the clear cover** each view mirrors the table: a bright annulus, with the dark hole in
  it, lies over part of the target, and there the rings lose their contrast. Four of the 19
  views drop out of a camera's intrinsics initialisation, and Zhang's method fits no camera to
  the 15 left. One camera's detections include gross mismatches: 4.2 px RMS against the true
  pixels, the others 0.06 px, the truth including the refraction. The real images, taken with a
  stated 1.5 mm cover but without this table, calibrated (0.12 px). So this is a prediction about
  the cell under a table, not a problem its own run had. The cover study (P24f) takes it up.

## Notes

1. **The replay is exact before rendering.** `real::replay::tests` builds the replay scene of a
   two-camera rig with distortion, a Scheimpflug tilt and `fx ≠ fy`, eye-in-hand and
   eye-to-hand, for a chessboard, a ChArUco board, a coded and a plain ring grid. Every
   ground-truth pixel is the calibration's own projection of calibration-rs's target point,
   within 1e-6 px; the target-frame mapping is exact to 1e-9 m. What a replay misses is
   therefore the render and the detector.
2. **The three-camera rig.** Its rings are large on the sensor (outer radius 4.8 mm and
   3.2 mm on the two targets, against 1.35 mm on the six-camera rig). Its detections are off
   their true pixels by 0.08 px and 0.04 px RMS, against 0.025 px on the six-camera rig, and the
   reprojection RMS (0.018 px) shows the error is systematic: the solve absorbs it into the focal
   lengths (all three up by 0.4–0.8 px) and the hand-eye. The cause is not defocus: at f/64 the
   large rings give the same (0.083–0.090 px, hand-eye 0.32 mm, 0.0095°). It is consistent with
   the projected centre of a large ring lying off the projection of its centre, which the
   detector does not fully correct; that is not shown here. With 8 views the hand-eye takes the
   bias whole. The gate is not relaxed; the replay reports what calibration-rs's detector does on
   this cell's images.
3. **The coded six-camera dataset.** `etendue real calibrate` with the bench's configuration
   changes, with and without its device spec (`--device-spec`), and without the cover and blur
   shift: the solve diverges (observability check failed; reprojection RMS about 4e20 px). `vcal
   run` 1.1.0 diverges the same way. That is a calibration-rs finding on that dataset, for
   upstream; there is no truth to replay.
4. **`kuka_1`** passes by 2 % on the reprojection RMS: calibration-rs's chessboard detector
   finds the replay's corners 0.098 px RMS from their true pixels, as noisy as the reprojection
   RMS itself. The real run's is 0.152 px.
