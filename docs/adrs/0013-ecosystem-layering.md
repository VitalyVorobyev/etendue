# ADR 0013: The Ecosystem's Dependency Rules and the Radiometry Crate (`etendue-radiometry`)

- Status: Accepted (2026-12-20, owner: split approved; rules set by the architect); amended by
  [ADR 0015](0015-light-design-in-etendue.md) (2026-12-22): light design is etendue's
- Date: 2026-12-20

## Context

Four workspaces make up the ecosystem: **calibration-rs** (the measuring side), **etendue** (the
integrator: the whole cell, the Blender reference, calibration against truth), **calib-light**
(light design: sources, station families, optimisers, a fast analytic image, its studio) and
**vision-guidance**. Lens and blur math already has one home, `etendue-optics` (ADR 0012). Light
transport did not: Fresnel and the ink-under-cover transfer, the annulus with soft edges, the
mirror image of a light in a cover, diffuse radiosity and the sensor readout each existed in
calib-light and in `etendue-core`, written twice and drifting (the migration list below measures
by how much). The owner decided (2026-12-20) to split the roles, remove the duplicates and state
the dependency rules.

## Decision

### 1. Roles: one formula, one home

- **calibration-rs measures.** It defines the camera models, the detectors and their vocabulary
  (`PointBlur`), and never depends on etendue or calib-light.
- **`etendue-optics` and `etendue-radiometry` are the only homes** of lens and blur formulas
  (ADR 0012) and of light-transport and readout formulas (this ADR). A second implementation of
  one of their formulas anywhere in the ecosystem is a defect, fixed by calling the leaf (adding
  to it first if it lacks the formula).
- **calib-light owns light design**: sources, station families, the optimisers and their
  objective, the KPIs, its studio. It depends on etendue only through those two leaf crates,
  never on `etendue-core`, `-scene`, `-synth` or `-cli`.
- **etendue consumes calib-light only through versioned documents** (the station document, read
  by `etendue station import`), never as a crate. etendue is the judge: the whole cell with its
  robot and rigs, the Blender reference render, calibration against truth.
- **vision-guidance** today pins `etendue-core`, `etendue-kinematics` and `etendue-scene` by git
  revision (`c412a90`, between v0.3.0 and v0.4.0) and `calib-light-physics` by git revision;
  nalgebra 0.34. Through `etendue-core` it takes calibration-rs's whole stack. It should take
  `etendue-optics` and `etendue-radiometry` for formulas (as calib-light does), keep
  `etendue-kinematics` and `etendue-scene` for robots and documents, take `etendue-core` only for
  what needs calibration-rs (the physical camera's pinhole), drop `calib-light-physics` once
  calib-light's copies are gone, and pin a release tag rather than a revision. This ADR changes
  nothing in that repository.

### 2. Leaf crates: rules, versions and pins

A leaf crate (`etendue-optics`, `etendue-radiometry`):

- depends on `nalgebra` 0.34 (default features off, `std`) and `libm` only, with `serde` behind
  an optional feature that also turns on `nalgebra/serde-serialize`; no calibration-rs, no
  etendue crate, no scene types, no I/O, no `getrandom`, no `rayon`;
- takes points, normals, poses and plain parameters, never a scene document or a "target frame";
- keeps its modules private and exports every public item from its root; types that may grow are
  `#[non_exhaustive]` (with constructors) once no consumer builds them with a struct literal;
- computes every transcendental through `libm` with a fixed operation order, so native and wasm
  agree to the bit (G0.1);
- is held to this by `cargo xtask check-layering` (`LEAVES`, `LEAF_EXTERNAL`).

**Pins.** A consumer pins one etendue release exactly: today a git tag (`tag = "v0.4.0"`, as
calib-light pins `etendue-optics`), crates.io once published. As of 2026-12-20 no etendue crate
is on crates.io (`cargo search etendue-optics` finds nothing). Every workspace takes `nalgebra`
0.34, calibration-rs's; a `nalgebra` bump is a breaking release of the leaves. The detector stack
(`ringgrid`, `calib-targets`, `chess-corners`) is pinned in every workspace to one set of versions
the pinned calibration-rs release accepts (calibration-rs 1.6.1: calib-targets 0.18.2, ringgrid
0.20.4, chess-corners 2.2.1); calib-light today asks for ringgrid 0.19.1 and chess-corners 2.1.0
(caret requirements), which it should raise to exact pins.

### 3. Conventions at the boundaries

- **Frames are converted in two places only**: calib-light's `target_frame` (its target's front
  faces −Z with +Y print-down; etendue's faces +Z with print-down −Y, a half turn about X) and
  etendue's `station import`. The leaves take poses in whatever frame the caller states, named
  `a_se3_b` as calibration-rs names them.
- **Documents follow calibration-rs's serde contract** (`tag = "type"`, `snake_case`, flattened
  parameter structs, aliases for renamed fields).
- **Provenance travels with sensor numbers**: each number in the station document is `measured`,
  `datasheet` or `assumed`, and `station import` reports it.
- **Units at a leaf's API are SI** (metres, seconds, watts; wavelengths in metres, except `qe_at`,
  whose curve is in nm as datasheets give it). Millimetres, milliseconds and micrometres are
  converted by the caller.

### 4. `etendue-radiometry`: what moved, what stayed

Moved from `etendue-core::radiometry` (results bit-identical, G0.1; every unit test moved with its
code):

- the sensor chain: `SensorNoise`, `signal`, `signal_for_snr`, `exposure_for_snr`,
  `saturating_exposure_s`, `photon_energy_j`, `qe_at`, `lambertian_radiance`,
  `pupil_solid_angle_sr`, `pixel_fraction`, the stripe's line density and Gaussian peak;
- Fresnel and the print transfer (`fresnel_reflectance`, its hemispherical and internal
  averages, `PrintTransfer`), the specular lobe (`fresnel_f0`, `ggx_alpha`, `ggx_reflection`);
- the annulus and its taper (`annulus_*`, `disc_irradiance`, `taper_profile`, `tapered_annulus_*`);
- the box radiosity (`BoxCavity`, `RectEmitter`, the view factors, `solve_radiosity`,
  `Radiosity`), with its own `Error` (an invalid input);
- the mirror criterion: `Plane`, `MirrorMap`, the footprint's polygons, `EmitterShape`, the
  sampled veil, the tiers, `evaluate_glare`.

The mirror criterion used calibration-rs's `CameraModel` only to back-project pixels, so the cut
is clean: the leaf's criterion takes a `RayView` (a closure giving each pixel's world ray, the
image size and the pupil's pose), and `etendue-core` keeps `radiometry::mirror::View` (a
`CameraModel` at a pose), `footprint::pixel_ray` and thin `evaluate`/`evaluate_in`/
`field_on_plane` adaptors that hand the leaf that closure. The criterion's end-to-end tests stay
there, since they build a calibration-rs pinhole.

`etendue-core::radiometry` re-exports everything under the paths it always had
(`radiometry::annulus::…`, `radiometry::mirror::fresnel::reflectance`,
`radiometry::radiosity::{Face, solve}`, …). Names too generic for a flat root carry a prefix in
the leaf (`fresnel_reflectance`, `polygon_area`, `GlareOptions`, `evaluate_glare`,
`solve_radiosity`, `BoxFace`, `BoxSeen`, …), and the old paths alias them back.

Stays where it is, and why:

- **`etendue-core::photometry`** (the camera equation through a `PhysicalCamera`: working
  f-number, tilt, relative illumination): it is bound to the calibration-rs camera. Its
  plain-number forms are a later addition to the leaf (B7 below).
- **`etendue-synth::sensor` and `photometry`** (noise sampling with seeded ChaCha, PRNU, the ADC):
  they draw random numbers, which a leaf does not. The deterministic readout arithmetic is a later
  addition (C9).
- **`etendue-synth::cell`, `glare`, `light_field`**: scene adaptors (enclosures, lights, prints
  and views from scene documents).
- **The mirror criterion's tiers, thresholds and driver** move with the leaf but remain etendue's
  KPI; calib-light keeps its own (`ViewLevels`), which measure a different thing.

### 5. The migration list: calib-light's copies

From a read of calib-light's `calib-light-physics` (`material`, `sensor`, `optics`, `source`,
`radiometry`) and `calib-light-core` (`station_design/{panel, emitter, profile, light_map,
mirror, polarization}`, `transport`, `sector_mask`), formula by formula; numbers are evaluated at
the stated inputs.

| calib-light | etendue-radiometry | Agreement |
|---|---|---|
| `fresnel_dielectric_sp` mean, `fresnel_unpolarized` | `fresnel_reflectance` | identical for `n > 1`; calib-light clamps `n ≥ 1`, so it has no inside-glass face and no total internal reflection |
| `fresnel_hemispherical` (400 midpoints) | `fresnel_hemispherical_reflectance` (Gauss–Legendre) | n = 1.5: 0.0917785 vs 0.0917780; calib-light 5e-7 high, etendue exact to 2e-12 |
| `DiffuseOptics::factor`, `Bonded` | `PrintTransfer::covered(n).factor` (times ρ) | same Saunderson formula term by term; differences ≤ 5e-7, from the quadrature above |
| `DiffuseOptics::factor`, `AirGap` | none | new capability (an incoherent plate crossed twice) |
| no cover: `factor = ρ` | `PrintTransfer::front(n)` | **disagree by 15 %**: calib-light gives a glossy ink front no transmission loss (`(1 − r̄ₑ)(1 − R(θ))` = 0.854 at n = 1.57, normal view); the same factor is missing from `AirGap` |
| `cover_double_pass_transmittance` (`LayeredDielectric`) | `PrintTransfer::covered` | **disagree by 1.8–2.3×**: no `1/n²` radiance law and no trapped-light series; at normal incidence, n = 1.5, πL/E is 0.184 against 0.088 at ρ = 0.2 (0.023 against 0.0098 at ρ = 0.025), and the contrast stays at the bare ratio (15.0 against 19.7 for 0.42/0.028) |
| `normal_incidence_fresnel` | `fresnel_f0` | identical |
| `ramp`, `RadialWindow::factor`, `RevolvedEmitter::taper` | `taper_profile` | identical raised cosine, zero at the edge, measured inward; calib-light clamps `d/w`. Its azimuth sectors (half power at the boundary) have no counterpart |
| `RevolvedEmitter::emitted_flux_w` | `tapered_annulus_area`, `tapered_annulus_radiance` | agree to rounding (0.22116812 m² for 0.09–0.35 m, tapers 0.1 m) |
| `RevolvedEmitter::irradiance_at` (2-D midpoint quadrature, true normal) | `tapered_annulus_irradiance` (closed form, element parallel to the ring) | level element: calib-light 2–3e-5 high (4e-4 under a hard edge). **Tilted element: etendue is wrong**, its closed form takes the element as level: +6.4 % at 20°, +15 % at 30°, +33 % at 45° (h = 0.15 m, on the axis); this fed the mirror criterion's tier-3 contrast (fixed by C1, 2026-12-20) |
| `lambertian_polygon_irradiance` (n-gon, horizon clip) | radiosity's `quad_irradiance` (private, quads); `EmitterShape::Rectangle` | same contour formula; etendue's mirror rectangle had **no horizon clip** and miscounted a rectangle crossing a tilted element's horizon (fixed by B3, 2026-12-20) |
| `mirror_hit_radii_m`, `sector_mask`, `specular_radiance` | `Plane::mirror`, `MirrorMap` | same line for a polished face and a point pupil; calib-light mirrors at the ink plane, etendue at the cover's top (2.0 mm on the table for d = 100 mm, t = 1.5 mm, h = 150 mm); etendue's is the physical plane |
| Gaussian mirror lobe with pupil blur | none (an anti-glare cover is reported, not modelled) | new capability; GGX tails are much heavier than a Gaussian of the same FWHM (at 15° from a 15° lobe: 0.14 against 0.06 of the peak) |
| GGX with Schlick Fresnel and Schlick-GGX shadowing | `ggx_reflection` (exact Fresnel, Smith G₁) | `principled_roughness` agrees; the BRDF differs: 0.93× at 30°/30°, 0.60× at 60°/60° (FWHM 15°, n = 1.57) |
| `transport.rs` radiosity (arbitrary patches, point form factors, row sums capped at 0.999, 12 Jacobi sweeps by default, absolute tolerance) | `solve_radiosity` (a box, exact rectangle view factors, area-averaged direct light, relative bound 1e-10) | same equation; calib-light's point form factors break reciprocity for near neighbours and its 12 sweeps leave about ρ¹³ unconverged (5.5 % at ρ = 0.8 closed) |
| `readout_pixel_emva1288`, `electrons_per_unit_radiance` | `signal`, `photon_energy_j`, `qe_at` (and `etendue-core::photometry`, `etendue-synth::sensor`) | photon energy and curve interpolation identical; calib-light's SNR omits the dark current; its camera equation (thin lens, cos⁴ object side) gives 2.8 % more electrons at f = 8 mm, focus 0.15 m, target 0.20 m, and diverges off axis for `m_p ≠ 1` or a tilted sensor; its preset gain `max_dn/FW` clips at 99.2 % of the well (etendue's default clips at it) |

Additions to `etendue-radiometry`, in order, so that calib-light can delete its copies:

**A. Reuse as is** (calib-light deletes its copy): A1 `fresnel_reflectance`; A2
`fresnel_hemispherical_reflectance`, `fresnel_internal_reflectance`; A3
`PrintTransfer::covered` for `Bonded`; A4 `fresnel_f0`, `principled_roughness`; A5
`taper_profile` and the `tapered_annulus_*` closed forms for flat level rings (replacing the
staircase export of `annulus_lights`); A6 `signal`, `exposure_for_snr`, `signal_for_snr`,
`saturating_exposure_s`, `photon_energy_j`, `qe_at`, `lambertian_radiance` (calib-light's SNR
gains the dark current); A7 `Plane`, `MirrorMap` for the mirror point (target pose through
`target_frame` first, the mirror at the cover's top).

**B. Small generalisations** (all done, 2026-12-20, "etendue-radiometry: tilted irradiance
fixed, and what calib-light needs from the leaf"):
- B1 done: `fresnel_reflectance_sp(cos_i, n) -> [f64; 2]` and `fresnel_amplitudes_sp` (signed,
  Hecht's convention; `None` under total internal reflection), with `fresnel_reflectance` their
  mean, bit-identical.
- B2 done: `raised_cosine_ramp(d, w)`, the ramp behind `taper_profile` (0 at and before the edge,
  as calib-light's clamp gives).
- B3 done: `polygon_irradiance(radiance, &[Point3], p, normal)` (any simple n-gon, one-sided by its
  Newell normal, horizon clip); the radiosity's quads share its contour sum, and
  `EmitterShape::Rectangle` uses it (its missing clip fixed: 9.6 % low for an element 0.1 m over a
  0.4 m panel tilted 70°).
- B4 done: `PrintTransfer::air_gap(n)` (the plate's two faces incoherently, the exchange between
  print and plate), `.with_front(n_front)` (bare, air gap, and bonded as the cover–film
  interface), `.with_absorption(alpha_per_m, thickness_m)`.
- B5 done: `ggx_ndf(cos_h, alpha)` and `smith_g1(cos, alpha)`, which `ggx_reflection` uses.
- B6 done: `Plane::new(origin, ex, ey)` (Gram–Schmidt).
- B7 done: `sensor_irradiance_per_radiance`, `paraxial_irradiance_per_radiance`,
  `relative_illumination`, `electrons_per_radiance_s`; `etendue-core::photometry` calls them. The
  working f-number stays `etendue-optics`'s.
- B8 done: `curve_at(&[[f64; 2]], x)`, behind `qe_at`.

**C. New capability**:
- C1 done: `disc_irradiance_at`, `annulus_irradiance_at`, `tapered_annulus_irradiance_at`, the
  exact irradiance on an element of any orientation (Lambert's contour around the circles in
  closed form, the horizon cut by an arc and its chord; the taper by the ramp average), within
  1.2e-7 of a brute-force quadrature over tilts 0–60° (gate 1e-4) and bit for bit the parallel
  forms at a level element. The mirror criterion's tier 3, `etendue-synth`'s `glare` and
  `light_field` and the studio take it through `EmitterShape::irradiance`.
- C2 done: `fresnel_conductor_sp(cos_i, n, k)`.
- C3 done: `Film`, `reflected_field`, `film_reflectance`, `ggx_film_reflection`,
  `film_diffuse_transmission` (linear polarisation, dielectric faces).
- C4 done: `cover_refraction_shift(t, n, cos_view)`.
- C5 done: `cosine_power_exponent` (one clamp policy: the FWHM held to 1°–179.9°, as calib-light
  holds it), `cosine_power_intensity`, `point_irradiance`, `cosine_power_irradiance`.
- C6 later: a revolved emitter (wall, cone, flat ring) with a profile callback.
- C7 later, the architect to decide its form first: an anti-glare mirror lobe. calib-light
  blurs the mirror image by a normalised two-dimensional Gaussian in direction space of the
  finish's FWHM (σ = FWHM/√(8 ln 2), 6.37° for 15°), combined in quadrature with the pupil's
  blur; etendue's GGX (`ggx_reflection`, α from `ggx_alpha`) has the same half width but heavy
  tails. At FWHM 15°, n = 1.57, the light on the normal and the viewer δ from the mirror
  direction, relative to each lobe's peak: δ = 5° 0.72 (GGX) and 0.74 (Gaussian), 10° 0.34 and
  0.29, 15° 0.15 and 0.063, 20° 0.069 and 0.0072, 30° 0.021 and 1.5e-5, 45° 0.0062 and 1.5e-11,
  60° 0.0032 and 6e-20; in absolute terms (sr⁻¹, Fresnel included) GGX's peak is 0.61× the
  Gaussian's, because its tails carry the rest.
- C8 later: radiosity on arbitrary planar patches with a visibility callback.
- C9 done: `Readout` (gain, black level, bits, full well, read noise, dark current), `readout`
  (EMVA 1288's mean and variance in electrons and DN, the SNR with the dark current and the
  quantisation), `Readout::full_well_gain`, `Readout::digitise` (one exposure's ADC, which
  `etendue-synth::sensor` calls); noise sampling and PRNU stay with the caller.

Pinned against calib-light's known defects (unit tests with the derivation in their doc
comments): total internal reflection inside glass (its `n ≥ 1` clamp), the exact hemispherical
mean (its 400 midpoints, 5e-7 high), the glossy front's 15 % (bare and air gap), Saunderson
against `LayeredDielectric` (0.088 against 0.184 at ρ = 0.2), the air gap's exchange (its
`AirGap` 4.6 % low at ρ = 0.2), exact Fresnel and Smith against Schlick (0.93× at 30°, 0.60× at
60°), the SNR's dark current, the gain that fits the well (its preset clips at 99.2 %).

Stays in calib-light: its material presets and empirical factors, the station families and power
model, the sector controller and the searches and optimisers, the objective and KPIs, the light
maps and linear response model, the adaptive emission nodes, visibility and occluders,
`target_frame`, its camera spec and PSF convolution, provenance tags, the importer and its UI.

## Consequences

- **A second leaf crate** in the workspace, the layering check (`LEAVES`), the feature matrix
  and CI's per-crate `--all-features` runs. etendue-core's public paths are unchanged; the only
  new type in them is `RayView`. Four result types are now `#[non_exhaustive]`, because no
  consumer builds them: `Signal`, `Glare`, `VeilGrid` and the radiosity's `Seen`. The others
  (`SensorNoise`, `Emitter`, `EmitterShape`, `Print`, `Pattern`, `Options`, `Criteria`, `Tiers`,
  `BoxCavity`, `RectEmitter`, the radiosity's `Irradiance`) were not, because etendue's code or
  tests built them with struct literals; they have constructors now and are `#[non_exhaustive]`
  too (2026-12-20), and the prefixed names are the definitions' own (`GlareOptions`, `BoxFace`,
  `evaluate_glare`, …), with `etendue-core`'s old paths aliasing them.
- **calib-light's numbers change** when it migrates: the bare and air-gap prints lose about 15 %,
  a `LayeredDielectric` cover about half its brightness, the SNR gains the dark current. etendue's
  changed with C1 and B3: the mirror criterion's and the light field's irradiance on a tilted
  target (no gate record depended on it; the level targets of G24.1 and G27.2 are unchanged).
- **Release coupling** as ADR 0012: both leaves version with the workspace, and a consumer pins
  one release of both.

## Alternatives considered

- **calib-light-physics as the home of light transport.** Rejected: etendue would depend on a
  design tool's crate, which inverts the judge's role, and calib-light-physics has no wasm parity
  rule.
- **Keep the mirror criterion in `etendue-core`.** Not needed: its only calibration-rs use was
  back-projection, which a closure carries.
- **One leaf for optics and radiometry.** Rejected: consumers of the lens model (vision-guidance)
  need no light transport, and the two evolve on different schedules.

## References

- [ADR 0001](0001-pivot.md) §2 (layering), [ADR 0012](0012-optics-crate.md) (the precedent)
- `docs/measurements/g0_1_wasm_parity.md` (the re-run on this change)
- `docs/kernel.md` (the module map)
