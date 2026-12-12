# ADR 0012: One Lens and Blur Model, in Its Own Crate (`etendue-optics`)

- Status: Proposed (2026-12-12, P25a; awaiting review)
- Date: 2026-12-12

## Context

The P25 blur study compared etendue's blur model with real calibration data and with the blur
models of three other workspaces (calib-light, calibration-rs, vision-guidance). Its findings:

- **The vocabulary was wrong.** The book turned a blur diameter into a Gaussian σ by `1/2.355`
  (0.425·c). What calibration-rs's detectors report (`PointBlur`: the covariance Σ of the best-fit
  Gaussian PSF, in px², including the pixel's `I/12`) is about 0.27·c on a uniform defocus disc,
  whose true second-moment σ is `c/4`. Airy's best-fit σ is about `0.42·λ·N_w`, not the first-zero
  diameter divided by 2.355.
- **Pupil magnification sets the focus plane of real cameras.** Real Scheimpflug cameras need
  `m_p ≈ 2.2–3.0` to put the plane of best focus where their blur says it is; with `m_p = 1` it is
  13–20° off. A calibrated (model) tilt τ′ is a physical tilt `atan(m_p tan τ′)`.
- **Compound tilts were refused.** `PhysicalCamera::new` refused a sensor tilted about both axes
  behind `m_p ≠ 1`, and real cameras have a small second tilt angle.
- **The circle of confusion was first order in the tilt:** against a brute-force pupil trace,
  1–2 % RMS at 5° but 6.5 % RMS, 12–15 % max at 15° (the study's mean-diameter measure).
- **Three copies of thin-lens depth of field** exist (etendue, calib-light, vision-guidance through
  calib-light), and only etendue's has pupils.

The owner decided that the ecosystem has one home for lens and blur math: a small leaf crate,
extracted from `etendue-core::optics`, which calib-light-physics and vision-guidance's `vg-sim`
call. They consume etendue by git revision, not from crates.io.

## Decision

### 1. A leaf crate, `etendue-optics`

`crates/etendue-optics` owns:

- the lens (`Lens`: focal length, f-number, principal-plane gap, entrance pupil), its optical
  points on the axis (`CardinalPoints`), the sensor plane and its tilt (`SensorPlane`);
- `CameraOptics`: the lens and the sensor placed in the camera's mechanical frame and focused,
  with images (`image_of`, `object_of`) and the sensor readout (`sensor_point`, `sensor_pixel`);
- the plane of best focus (`FocusPlane`), the defocus footprint (`DefocusFootprint`), the circle
  of confusion and the depth of field, the Airy disc, the pixel aperture;
- the blur budget in the detectors' vocabulary (`BlurSettings`, `BlurBudget`).

Its dependencies are `nalgebra` 0.34 and `libm`, and `serde` behind an optional feature (for the
plain data types, which `etendue-core` serialises to the studio). It has no calibration-rs types
and no etendue crate. It does no I/O, draws no entropy, and uses `libm` for every
transcendental, so native and wasm agree to the bit (G0.1). `cargo xtask check-layering` keeps it
a leaf: no workspace dependency, and only those three external crates.

### 2. It is the single home; `etendue-core` keeps the calibration-rs bridge

- `etendue-core`'s `PhysicalCamera` is a `CameraOptics` (it dereferences to it) plus the
  calibration-rs bridge: the tilted-sensor homography decomposed into `K · H(τ′)`, the
  `CameraParams` pinhole, projection and back-projection. `etendue-core::optics` re-exports the
  crate's types, so `etendue_core::optics::…` paths keep working.
- calib-light-physics and `vg-sim` call it in place of their own `defocus_coc_px` and
  `effective_psf_*` (P25d). No other workspace keeps a copy of thin-lens depth of field.
- calibration-rs stays the measured side (`PointBlur`, `BlurShift`), and defines the vocabulary.

### 3. The vocabulary: Σ in px², including the pixel

A point's predicted blur is the covariance calibration-rs's detectors report:

```text
Σ_det = k_d² · Σ_defocus + (σ_airy² + σ_floor² + 1/12) · I     (px²)
sigma_px = √(tr Σ_det / 2)                                       (as PointBlur::sigma_px)
```

- `Σ_defocus`: the second moment of the geometric defocus footprint (§4).
- `σ_airy = 0.42 · λ · N_w`: the least-squares Gaussian fit to the peak-normalised paraxial Airy
  intensity (0.4206; `0.21 λ/NA`, Zhang, Zerubia and Olivo-Marin 2007). The Airy pattern has no
  finite second moment, so a fit is the only Gaussian equivalent. A unit test re-derives it.
- `σ_floor`: a per-camera floor measured on real images (aberrations, the print or display),
  default 0.
- `1/12`: a square pixel's aperture.
- `k_d`: the detector constant, the ratio of the σ a detector reads to the footprint's
  second-moment σ. A Gaussian edge fitted to a uniform disc reads about 0.27·c against the
  disc's 0.25·c (≈ 1.08), but the ratio depends on the target kind and the detector. It defaults
  to 1 and is calibrated per target kind later (P25 gate: ±0.02); it is never baked in.

The design tool keeps its diameters (`coc_px`, the Airy first-zero diameter, their root sum of
squares as the head's and rig's blur limit). The book states both and how they convert.

### 4. The defocus footprint is exact

An ideal lens is a collineation: a uniformly filled entrance pupil maps to a uniformly filled exit
pupil of radius `m_p f / 2N`, and every ray from a point passes through its image X′. The
footprint is that disc projected from X′ onto the tilted sensor, `B u / (1 − γ·u)` with `u`
uniform on the unit disc, and its first and second moments have closed forms (`etendue-optics`
`psf`). It is exact for any tilt and any `m_p > 0`, for an unvignetted pupil and no aberration.
Gate G25.1 checks it against a brute-force pupil trace: σ to 6e-13 (relative), the centroid to
2e-12 px, the plane of best focus to 8e-14, against thresholds of 1 %/3 %, 0.002 px and 1e-9.

- The circle of confusion (`coc_m`) is `4 σ` of the footprint: the diameter of the uniform disc
  with its second moment. Without tilt that is the old disc, unchanged; with tilt it replaces the
  first-order formula (13.7 % RMS, 47.6 % max as σ over G25.1's cameras).
- The plane of best focus is the sensor's conjugate in closed form (the hinge rule), a
  `FocusPlane`. It depends on the conjugates only.
- The depth of field stays the axial, untilted formula; with a tilt θ the on-axis footprint is
  larger by about `θ²/4`.

### 5. A compound tilt behind `m_p ≠ 1`: optics yes, calibration-rs pinhole no

`CameraOptics` accepts any tilt and any `m_p`, so blur, the focus plane and images exist for such
a camera. `PhysicalCamera::new` still refuses it, because its projection cannot be expressed in
calibration-rs's model, in any frame:

- The physical map from P's normalised coordinates to pixels is
  `H_phys = K_A · R_s · diag(1/m_p, 1/m_p, 1)`: chief-ray slopes are divided by `m_p`, then a
  central projection from E′ onto the sensor (`R_s` its rotation, `K_A` skew-free).
- calibration-rs's `K · H(τ′)` equals `K″ · R(τ′)`, a skew-free upper-triangular matrix times a
  rotation. A rotation of P multiplies on the right by another rotation.
- By the uniqueness of the RQ decomposition, a 3×3 matrix is a skew-free K times a rotation only
  if its own RQ factor has no skew. That factor is read from `Ω = H Hᵀ`, which does not change
  under any right rotation. Its skew term is proportional to `(1 − 1/m_p²) · u · v / m_p²`, with
  `(u, v)` the lens axis's components along the sensor's rows and columns: zero only for
  `m_p = 1` or a tilt about one sensor axis.
- So the camera has a skew (1.6e-3 of fy at a (15°, 0.46°) tilt with `m_p = 2.3`, about 0.9 px at
  540 px from the centre), and calibration-rs's intrinsics have none (since 0.10). A test
  (`optics::camera`) checks the invariant. Representing it would need a skew in calibration-rs's
  intrinsics (an upstream change) or an approximate pinhole, which this ADR does not adopt.

A consequence for P25b and the twin: a real camera is projected by its calibrated pinhole, and
needs from the optics only its blur. Its optics are a `CameraOptics` with the physical tilt
`atan(m_p tan τ′)` per axis, which the refusal does not touch.

### 6. Conventions are stated in the crate

The crate documentation gives the frames (the mechanical frame M at the image-plane datum S,
OpenCV axes), the focus distance (from S, as a focus scale; for a thin lens at the projection
centre focused at `s₀` from it, `D = s₀ + v₀`), the tilt (`Ry(τy)·Rx(τx)`, calibration-rs's
rotation, the physical sensor), the readout (upright, from the principal point), and the units
(m, rad; px and px² on the image). Distortion is not the crate's.

## Consequences

- **One model for three workspaces**, with an exact reference (the footprint is closed form and
  the trace is in the tests). The other workspaces' copies go in P25d.
- **Numbers that change meaning:** none displayed. `coc_px` is still a diameter; with a tilted
  sensor it is now exact (larger or smaller than before by up to the old formula's error). The
  head's optimum and the rig's coverage move accordingly, within their gates.
- **Release coupling.** The crate's version follows the workspace; the consumers pin a git
  revision. Every consumer must stay on one nalgebra 0.34 with etendue, as calibration-rs does.
- **A new crate in the feature matrix and the layering rules** (CLAUDE.md, `check-layering`, CI).
- **Image blur is not here.** Applying a per-pixel PSF to images (P25b) is rendering, and belongs
  to `etendue-synth`; the crate gives its kernel's moments.

## Alternatives considered

- **calibration-rs core.** Rejected: image formation is out of its scope, and calib-light chose
  not to depend on it.
- **`etendue-core` as it was.** Rejected: its consumers would take calibration-rs's types and
  solvers for a lens formula.
- **calib-light-physics as the home.** Rejected for the optics: it has no pupils and no ray-trace
  check. It stays a natural seed for the image operators (sensor, convolution).
- **A fast approximation instead of the closed form.** Not needed: the exact moments cost a few
  dozen flops and one square root.
- **An approximate skew-free pinhole for compound tilts behind `m_p ≠ 1`.** Not adopted (§5);
  it would misplace pixels by up to about a pixel, and the twin does not need it.

## References

- `docs/pivot/PLAN.md` P25 (gates)
- `docs/measurements/g25_1_psf_model.md` (G25.1)
- [ADR 0008](0008-physical-optics.md) §3, §6 (the physical camera; amended by this ADR)
- calibration-rs `PointBlur` (`sigma_px = √(tr Σ/2)`)
- B. Zhang, J. Zerubia, J.-C. Olivo-Marin, "Gaussian approximations of fluorescence microscope
  point-spread function models", Applied Optics 46 (2007) 1819–1829
