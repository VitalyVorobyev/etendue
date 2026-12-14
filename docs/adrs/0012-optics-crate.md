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
  13–20° off. A calibrated (model) tilt τ′ about one axis is a physical tilt `atan(m_p tan τ′)`.
- **Compound tilts were refused.** `PhysicalCamera::new` refused a sensor tilted about both axes
  behind `m_p ≠ 1`, and real cameras have a small second tilt angle.
- **The circle of confusion was first order in the tilt:** against a brute-force pupil trace,
  1–2 % RMS at 5° but 6.5 % RMS, 12–15 % max at 15° (the study's mean-diameter measure).
- **Three copies of thin-lens depth of field** exist (etendue, calib-light, vision-guidance through
  calib-light), and only etendue's has pupils.

The owner decided that the ecosystem has one home for lens and blur math: a small leaf crate,
extracted from `etendue-core::optics`, which calib-light-physics and vision-guidance's `vg-sim`
call. They consume it from crates.io: the etendue crates are published from 0.4.0, and the
consumers pin a release, never a git revision.

## Decision

### 1. A leaf crate, `etendue-optics`

`crates/etendue-optics` owns:

- the lens (`Lens`: focal length, f-number, principal-plane gap, entrance pupil), its optical
  points on the axis (`CardinalPoints`), the sensor plane and its tilt (`SensorPlane`);
- `CameraOptics`: the lens and the sensor placed in the camera's mechanical frame and focused,
  with images (`image_of`, `object_of`) and the sensor readout (`sensor_point`, `sensor_pixel`);
- the plane of best focus (`FocusPlane`), the defocus footprint (`DefocusFootprint`), the circle
  of confusion and the depth of field, the Airy disc, the pixel aperture;
- how a point fills the entrance pupil (`PupilWeighting`: uniform, an isotropic point source,
  a Lambertian surface element);
- the blur budget in the detectors' vocabulary (`BlurSettings`, `BlurBudget`);
- the conversions a consumer needs at its boundary: the focus distance from the datum, the front
  principal plane or the entrance pupil (`FocusReference`, `Lens::datum_focus_distance_m`), and
  calibrated against physical tilt (`model_tilt_from_physical`, `physical_tilt_from_model`).

Its dependencies are `nalgebra` 0.34 and `libm`, and `serde` behind an optional feature, which
derives serde for every public data type (and so turns on `nalgebra`'s serde, since the planes,
footprints and budgets hold `nalgebra` vectors and matrices). `CameraOptics` itself is not
serialised: it is built, and validated, from a `Lens` and its settings. It has no calibration-rs types
and no etendue crate. It does no I/O, draws no entropy, and uses `libm` for every
transcendental, so native and wasm agree to the bit (G0.1). `cargo xtask check-layering` keeps it
a leaf: no workspace dependency, and only those three external crates.

**The API is the crate root.** Its modules are private and every public item is re-exported from
the root, so the file layout is not semver surface. The data types that may grow (`Lens`,
`Focusing`, `FocusReference`, `PupilWeighting`, `BlurSettings`, the result structs) are
`#[non_exhaustive]`: they are built with constructors and `with_*` methods (`Lens::new(f, N)` is
a thin lens; `.with_pupil_magnification(m_p)`, …), and read through public fields.

**The public types are `nalgebra` 0.34's** (`Point3`, `Vector3`, `Matrix2`, `Isometry3`). A
consumer uses the same `nalgebra` 0.34 (a semver-incompatible second `nalgebra` would make them
different types), as calibration-rs and etendue do; a `nalgebra` bump is a breaking release of
this crate.

### 2. It is the single home; `etendue-core` keeps the calibration-rs bridge

- `etendue-core`'s `PhysicalCamera` holds a `CameraOptics` (`PhysicalCamera::optics`; it does
  not dereference to it, so the optics' physical tilt and the pinhole's calibrated tilt are not
  confusable at a call site) plus the calibration-rs bridge: the tilted-sensor homography decomposed into `K · H(τ′)`, the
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

The budget is a model of a Gaussian-fitting detector, not a consequence of second moments adding
under convolution: they add where they exist (the footprint, the pixel box), but the Airy pattern
has none and enters as a fitted σ, the floor is an empirical σ, and the sum of variances of a disc
and a Gaussian is not what a Gaussian fit reads off their convolution. `k_d` multiplies the
defocus term only, because the defocus footprint is the only term that is not already in the
detector's terms (the Airy σ is a Gaussian fit, the floor is measured, `1/12` is calibration-rs's
own pixel term); calibrated on the mix, it absorbs the rest.

The design tool keeps its diameters: `coc_px` (`4σ` of the uniformly filled footprint), the Airy
disc's first-zero diameter `2.44 λ N_w`, and their root sum of squares as the head's and rig's
blur limit. That is the classical spot-diameter rule, and it is kept so a blur limit means what it
meant and the head's optimum and the rig's coverage do not move (G10, G11); the Airy pattern's
`4σ_airy` would be `1.68 λ N_w`. The book states both vocabularies and how they convert.

### 4. The defocus footprint, and what it is exact for

An ideal lens is a collineation: the entrance pupil maps to the exit pupil of radius `m_p f / 2N`
(upright, so a ray's pupil coordinate `u` is the same on both), and every ray from a point passes
through its image X′. The footprint is the exit pupil projected from X′ onto the tilted sensor,
`B u / (1 − γ·u)`, and its centroid and covariance are the moments of that map under the weight
each pupil element carries. Every number below is exact for an **ideal lens** (no aberration, no
vignetting) in **geometric optics**, for the **pupil weighting** named:

- **Uniform** (every element of the entrance pupil carries the same flux, the far-field limit):
  the moments are in closed form, for any tilt and any `m_p > 0`.
- **A point source** (weight `cos θ_p / r²`, the element's solid angle) and **a Lambertian
  surface element** (`cos θ_s cos θ_p / r²`): the same moments under the weight, by a fixed
  16 × 32 Gauss–trapezoid rule over the pupil. The integrand is analytic out to a radius the
  model keeps at least 2 (it refuses `|γ| > 1/2` and points within four pupil radii of the
  pupil), so the rule is exact to rounding; a test checks it against a rule four times finer.
  The weight varies across the pupil by `≈ 3 ρ_E sin θ / L` (point source; θ the field angle,
  `L` the distance, `ρ_E` the entrance pupil's radius), which moves the centroid at first order,
  by `≈ 1.5 (ρ_E sin θ / L) σ`, and σ only at second.

Gate G25.1 checks each weighting against a brute-force pupil trace whose rays carry their flux
from first principles (σ, centroid, plane of best focus; thresholds 1 % RMS / 3 % max, 0.002 px,
1e-9). The model agrees to rounding: σ to 2e-12 (relative), the centroid to 3e-12 px, the plane
of best focus to 1e-14. The weighted centroids move up to 5.6 px from the uniform ones on G25.1's
large blurs (3.7 % of σ at most), and σ by at most 0.11 %.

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
`physical_tilt_from_model(τ′, m_p)`, which the refusal does not touch. That conversion inverts the
homography's last row, `n(τ′) ∝ (n_x(τ)/m_p, n_y(τ)/m_p, n_z(τ))`, which a calibration (and
`PhysicalCamera`) identifies τ′ by. About one axis it is exact, `tan τ = m_p tan τ′`. About both
with `m_p ≠ 1` no skew-free model holds the camera, and the error is its skew: over tilts up to
15° on one axis and 1° on the other and `m_p ∈ [0.5, 3]`, at most 1.3e-2 of the focal length
(`m_p = 0.5`; 3.9e-3 at `m_p = 2.3`), about 7 px and 2.1 px at 540 px from the principal point.
The per-axis rule `atan(m_p tan τ′)` this ADR first gave differs from the conversion in `τy` by up
to 0.087° there (`tests/tilt_conversion.rs`).

### 6. Conventions are stated in the crate

The crate documentation gives the frames (the mechanical frame M at the image-plane datum S,
OpenCV axes), the focus distance (from S, as a focus scale; from the front principal plane, as
thin-lens formulas have it; from the entrance pupil, as simulators place the in-focus plane; the
conversions are exact), the tilt (`Ry(τy)·Rx(τx)`, calibration-rs's rotation; the physical tilt
against the calibrated one, at most 45° about an axis), the readout (upright, from the principal
point), the pupil weighting, and the units (m, rad; px and px² on the image). Distortion is not
the crate's.

## Consequences

- **One model for three workspaces**, with an exact reference (the footprint is closed form and
  the trace is in the tests). The other workspaces' copies go in P25d.
- **Numbers that change meaning:** none displayed. `coc_px` is still a diameter; with a tilted
  sensor it is now exact for a uniformly filled pupil (larger or smaller than before by up to the
  old formula's error). The head's optimum and the rig's coverage move accordingly, within their
  gates (`docs/measurements/p25a_rerun.md`).
- **Release coupling.** The crate is published to crates.io with the workspace's version, from
  0.4.0; consumers pin a release. Its public types are `nalgebra` 0.34's, so every consumer stays
  on one `nalgebra` 0.34 with etendue, as calibration-rs does, and a `nalgebra` bump is a breaking
  release.
- **Breaking changes in `etendue-core` 0.4.0:** `PhysicalCamera` no longer dereferences to its
  optics (`optics()`); `plane_of_best_focus` is infallible and returns a `FocusPlane`; `tilt()` is
  `physical_tilt()` beside `model_tilt()`; `Lens` and the other data types are
  `#[non_exhaustive]` (constructors and `with_*`); `CardinalPoints` has no `sensor` field (it was
  always 0, the datum); `defocus_footprint` takes a `PupilWeighting`. The changelog lists them.
- **A new crate in the feature matrix and the layering rules** (CLAUDE.md, `check-layering`, CI).
- **Image blur is not here.** Applying a per-pixel PSF to images (P25b) is rendering, and belongs
  to `etendue-synth`; the crate gives its kernel's moments.
- **One stated exception: `etendue real blur`'s free plane** (`etendue-cli`
  `real/blur/plane.rs`, P25b). To test a lens model's plane of best focus, the blur fit also fits a
  plane free of any lens: `σ² = σ₀² + 1/12 + (κ g |1/z − 1/z_plane|)²`, five parameters, `z_plane`
  where the ray meets the plane. It is a measurement model, not the lens's: it has no pupil, no
  focal length and no tilt, and is meant to disagree with this crate's footprint where the lens
  model is wrong. Putting it here would add a public law that no lens obeys exactly to a crate
  whose API is kept small for consumers outside etendue; it stays with the one command that fits
  it, which uses this crate for every lens quantity it reports.

## Alternatives considered

- **calibration-rs core.** Rejected: image formation is out of its scope, and calib-light chose
  not to depend on it.
- **`etendue-core` as it was.** Rejected: its consumers would take calibration-rs's types and
  solvers for a lens formula.
- **calib-light-physics as the home.** Rejected for the optics: it has no pupils and no ray-trace
  check. It stays a natural seed for the image operators (sensor, convolution).
- **A fast approximation instead of the closed form.** Not needed: the exact uniform moments cost
  a few dozen flops and one square root.
- **A first-order expansion of the pupil weighting.** Rejected: its neglected terms are of order
  `R ε²` (R the footprint's radius, `ε ≈ ρ_E sin θ / L` up to 0.02 over G25.1's points), about
  0.04 px on a 100 px footprint, twenty times G25.1's 0.002 px; a controlled expansion to the
  needed order is longer than the quadrature. The quadrature costs 512 evaluations per
  weighted footprint and is exact to rounding in the model's domain.
- **An approximate skew-free pinhole for compound tilts behind `m_p ≠ 1`.** Not adopted (§5);
  it would misplace pixels by up to about a pixel, and the twin does not need it.

## References

- `docs/pivot/PLAN.md` P25 (gates)
- `docs/measurements/g25_1_psf_model.md` (G25.1)
- [ADR 0008](0008-physical-optics.md) §3, §6 (the physical camera; amended by this ADR)
- calibration-rs `PointBlur` (`sigma_px = √(tr Σ/2)`)
- B. Zhang, J. Zerubia, J.-C. Olivo-Marin, "Gaussian approximations of fluorescence microscope
  point-spread function models", Applied Optics 46 (2007) 1819–1829
