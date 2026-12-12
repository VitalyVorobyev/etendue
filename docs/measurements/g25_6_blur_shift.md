# G25.6: the blur shift ideal optics estimate

- **Gate G25.6** (P25b, `docs/pivot/PLAN.md`), threshold set by the owner before measuring: a
  synthetic tilted rig with ideal optics, through render → blur → detect → calibrate with
  calibration-rs's blur-shift model on, with a blur spread of at least 5 %, estimates a blur shift
  **|c| ≤ 0.02** per camera (`c = (u, v)`, px of centre shift per px of blur σ).
- **Result: PASS.** |c| = 0.0027 (`cam_left`, c = (−0.0007, 0.0026)) and 0.0137 (`cam_right`,
  c = (0.0097, −0.0097)); blur spread (the relative standard deviation of the σ calibration-rs
  measures) 57 % and 49 %. All 24 views used, no detection rejected. `cam_right`'s is 69 % of the
  limit.
- Measured 2026-12-13 on branch `p25b/image-blur` at `f8b1f05` (the production path with the
  frame's margin, `apply_with_margin`), calibration-rs 1.1.0, Apple M4 Pro, release build, 207 s;
  the blur, field and operator, 2.9 s per 1280×1024 image at 2× with the machine shared.
  Earlier runs: 0.0015 and 0.0146 at `44e56f2` (the edge replicated instead of a margin, the
  operator before the review's rewrite); 0.0037 and 0.0137 at `f20da66`, before the kernel drew
  the pupil fill as a density ramp.

## Procedure

```bash
cargo test --release -p etendue-cli --test g25_6_blur_shift -- --ignored --nocapture
```

`crates/etendue-cli/tests/g25_6_blur_shift.rs`:

- **The cell** is `examples/closed_loop_ur5e` (a two-camera rig on a UR5e's flange, a 6×9
  chessboard of 20 mm squares on the table, 24 captures, 1280×1024) with ideal optics: no
  distortion, a thin lens of each camera's focal length (`fx · pitch`) on 5.86 µm pixels at f/2.8,
  `m_p = 1`, the sensors tilted (`tilt_x, tilt_y`) by (0.06, −0.02) and (−0.04, 0.03) rad. The
  scenario keeps the board centre 0.536 m from both cameras in every view; the focus, 0.464 m from
  the image plane (nearer than the board), puts the median view's board-centre σ at 1.5 px
  (1.34–1.50 px over the views; the corners spread further with the board's slant).
- **The images**: each view's chief-ray projection of the print, each sub-pixel integrated over
  its area at 2× supersampling (`blur::reference::Planar::raster`, N-rooks 3×3 per node, as the box
  remap of a supersampled render supplies it), blurred by the production operator
  (`BlurCamera::field` over the board's plane with Lambertian pupil weighting,
  `BlurOperator::apply_supersampled` at 2, the Airy Gaussian at 550 nm, no floor), written as
  12-bit PNGs without noise.
- **The calibration**: calibration-rs's `DatasetRun` on the emitted `dataset.json`, chessboard
  detection with `measure_blur`, the rig hand-eye workflow with
  `{"camera": {"model": {"sensor": "scheimpflug"}}, "target": {"blur_shift": {}}}`; `c` is the
  export's `blur_shifts`.

## Reading

An ideal lens moves a blurred feature by its footprint's centroid offset, and the detector may
move it further on an asymmetric PSF. On a tilted sensor the centroid alone is a fraction
`tan τ / (4 N_w)` of σ along the tilt: about 0.0054 for `cam_left` (|τ| = 0.063 rad) and 0.0043
for `cam_right` (0.050 rad) at f/2.8, so |c| ≈ 0.004–0.006 if `c` absorbed that term whole.
`cam_left` estimates half of it; `cam_right`'s 0.0137 is about 3 times it. Where the rest comes
from is not settled. One cheap check did not resolve it: the same rig untilted
(`G25_6_UNTILTED=1`, a diagnostic) has a blur spread of only 9 % (the board at one depth, σ 1.50 px
at its centre in every view), and `c` is then not identified (|c| = 1.11 and 0.68, both far
outside any plausible value), so it says nothing about the tilted rig's remainder. The candidates
are the Lambertian weighting's centroid (in the field), the detector's response to the projective
disc's asymmetry, and what the calibration's other parameters leave to `c`.

The real cameras' measured shifts (20–60× the ideal value, P25 study) are well beyond both
cameras' values here, so they are not a property of ideal optics, and a replay does not reproduce
them: `c` stays open (PLAN.md, P25).
