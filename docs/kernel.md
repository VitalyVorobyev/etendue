# The optics kernel (`etendue-core`): developer notes

The book's "Models and algorithms" part explains the models to users. This file keeps what only
a developer of `etendue-core` needs: the module map, the API shapes, what the removed legacy
kernel was, and which tests guard what. It
absorbs the dev-only parts of the book pages that were removed for v0.2.0 (`thick_lens.md`,
`gaussian_psf.md`, `scheimpflug_solver.md`, `symmetric_rigs.md`, `working_volume.md`,
`scene_and_geometry.md`).

The rustdoc (`cargo doc --no-deps -p etendue-core`) is the reference; this is the map.

## The modules

| Modules | Used by |
|---|---|
| the `etendue-optics` crate (`CameraOptics`, the defocus footprint, the focus plane, the blur budget; ADR 0012), re-exported as `optics::*` | `PhysicalCamera`, `head`, `rig`, `photometry`; `etendue-synth::blur` (the render's blur, and the wasm blur preview: `blurField`, `blurKernel`, `blurFocusLine`); calib-light and vision-guidance (P25d) |
| `optics::camera` (`PhysicalCamera`, ADR 0008), `optics::paraxial`, `from_scene`, `head`, `rig` | the CLI (`load` resolves scenes), `etendue-synth`, `@etendue/wasm`, the studio |
| `scene` (`LaserEntity`, `TargetEntity`, `MeshTarget`), `laser::{plane, width, intersect, cover}`, `geom` | `etendue-synth::laser`, `laser_cover`, `laser_render` |
| `assembly` (a rig's lasers against its cameras' image rows, the polygon they close) | the CLI (`real station`, `project check`) |
| the `etendue-radiometry` crate (the stripe's chain and the sensor's signal, Fresnel and the print under a cover, annuli, the box radiosity, the mirror criterion; ADR 0013), re-exported as `radiometry::*` under its old paths | everything below that names `radiometry`; calib-light (the migration list of ADR 0013) |
| `radiometry` | `head::radiometry` (the stripe's electrons, noise and SNR), `photometry` |
| `radiometry::{annulus, annulus_taper, lobe}` | `etendue-synth::job` (an annular light's radiance, a surface's GGX roughness), the G24 gates |
| `radiometry::mirror` (the mirror-footprint glare criterion; `View`, the calibration-rs camera whose pixel rays the crate's criterion takes, is the one part that stays in `etendue-core`) | `etendue-synth::glare` (`etendue glare`, the wasm `mirrorGlare`, the studio's Reflections overlay) |
| `radiometry::radiosity` (a matte box lit by strips: wall radiance, irradiance inside, what a ray sees) | `etendue-synth::cell` (a scene's enclosure and its `area` lights), gate G28.2, the white-cell study (P28); `etendue-synth::light_field` (P30) |
| `radiometry::mirror` and `radiometry::radiosity` together | `etendue-synth::light_field` (a cell's light field at a pose; the wasm `solveCell`, `lightField`, `cellPatches`, `cellIrradiance`; the studio's meter, walls, Reflections and camera read-out) |
| `radiometry::{annulus, mirror, radiosity}`, `photometry`, `from_scene::camera_optics` | the `etendue-light` crate (ADR 0015): a cell's light solved once (`solve`), read per marker and view (`view`), scored (`score`) and searched (`search`) |
| `photometry` | `etendue-synth::photometry` (the photometric sensor of `etendue render --photometric`) |
| `optics::equivalent` (`thin_lens_optics`) | `etendue real replay` (the photometric optics of a camera known only by its calibration) |
| `solver::nelder_mead`, `library` | `head::optimise`; library content hashes |

### The egui-era kernel, removed in P19f

The first kernel (the egui app's, before ADR 0008) modelled a camera as `CameraEntity` with a
`ThickLens` whose origin was the rear principal point H′, and computed blur with the thick-lens
CoC formulas of `docs/derivations/scheimpflug_pobf.md` (`optics::coc`, the Gaussian `psf`). Its
analyses were the working volume, the defocus map and the voxelised overlap, its designer the
Scheimpflug solver (G9.2), and `laser::project` imaged stripes through `CameraEntity`. Once
`PhysicalCamera` replaced the camera model nothing outside `etendue-core`'s own tests used any of
it, and P19f (v0.3.0) removed it: about 4,800 lines.

| Removed | The product's equivalent |
|---|---|
| `CameraEntity`, `ThickLens`, `optics::coc`, `psf` | `CameraOptics` through `PhysicalCamera::optics` (`coc_m`, `coc_px`, `plane_of_best_focus`) |
| `analysis::working_volume`, `defocus_map` | `Head::map` |
| `analysis::voxelized_overlap` | `rig::coverage` |
| `solver::solve_scheimpflug` | `Head::scheimpflug`, `Head::optimise` |
| `laser::project` | `etendue-synth`'s stripe images through the physical camera |

Two conventions of the old layer still matter when reading its derivation or old measurements:
its camera origin was H′ with the focus distance `s_o` measured from H′ (the physical camera's is
the image-plane datum S, `D` from S), and its `tau_x` was the negative of calibration-rs's
`tilt_x`. The physical camera uses calibration-rs's angles throughout. `tests/head.rs` keeps the
derivation's plane-of-best-focus closed form as an independent check of the hinge rule.

## The radiometry (`etendue-radiometry`, ADR 0013)

A leaf crate on `nalgebra` and `libm` only (serde behind its `serde` feature, which `etendue-core`
turns on), the ecosystem's single home for light transport and readout, as `etendue-optics` is for
the lens. Its modules are private and every public item is exported from the crate root; names
too generic for a flat root carry a prefix in their own definitions (`fresnel_reflectance`,
`polygon_area`, `GlareOptions`, `evaluate_glare`, `solve_radiosity`, `BoxFace`, …), so their
Debug output and their names agree. Its data types that may grow are `#[non_exhaustive]` with
constructors (`SensorNoise::new`, `Emitter::new`, `EmitterShape::annulus`, `Print::new`,
`Pattern::new`, `GlareCriteria::new`, `BoxCavity::new`, `RectEmitter::new`, `Readout::new`; the
options by `Default` and field assignment). Beside what moved from `etendue-core` it holds, for
calib-light (ADR 0013, groups B and C): the exact irradiance of a disc, an annulus and a soft
annulus on a tilted element (`*_irradiance_at`, `tilted`: Lambert's contour around the circles,
the horizon cut by an arc and its chord) and of an n-gon (`polygon_irradiance`); s and p Fresnel
amplitudes and reflectances and a conductor's (`fresnel`); the print over an air gap, with
absorption and with a glossy front, and the cover's refraction shift (`cover`); the GGX pieces
(`ggx_ndf`, `smith_g1`); the raised-cosine ramp; `Plane::new`; the camera equation in plain
numbers (`camera_equation`, which `photometry` calls); a tabulated curve (`curve_at`); point and
cosine-power LEDs (`led`); the EMVA 1288 readout's mean and variance and the ADC's digitisation
(`readout`, which `etendue-synth::sensor` calls).
`etendue-core::radiometry` re-exports everything under the paths below
(`radiometry::mirror::fresnel::reflectance`, `radiometry::radiosity::{Face, solve}`, …), so they
name the same items; `radiometry::radiosity::solve` returns `etendue-core`'s error. The mirror
criterion sees through a `RayView` (the world direction of each pixel's ray), which
`radiometry::mirror::View` builds from calibration-rs's `CameraModel`
(`footprint::pixel_ray`): that adaptor and the criterion's end-to-end tests stay in
`etendue-core`. The closed forms are described below under their `etendue-core` paths.

## The optics (`etendue-optics`, ADR 0012)

A leaf crate on `nalgebra` and `libm` only (serde behind its `serde` feature, which `etendue-core`
turns on), the ecosystem's single home for lens and blur math. Its modules are private and every
public item is exported from the crate root; the data types that may grow are `#[non_exhaustive]`
(constructors and `with_*`). Its crate docs state the conventions (frames, the focus distance and
where it is measured from, physical against calibrated tilt, pupil weighting, units, the blur
vocabulary).

- `Lens::new(f, N)` (a thin lens) `.with_principal_gap_m(g)`, `.with_entrance_pupil_m(e)` or
  `.with_pupil_magnification(m_p)`, `.with_focusing(…)`; `Lens::datum_focus_distance_m(reference,
  distance)` converts an in-focus distance from H or E (`FocusReference`) to the datum form.
- `CameraOptics::new(lens, pixel_pitch_m, focus_distance_m, tilt, principal_point)`, for any
  physical tilt up to `MAX_SENSOR_TILT_RAD` (45°) per axis and any `m_p > 0`.
  `from_image_distance` takes `v0 > f` in place of `D` (the only way to `v0 / d ≥ 1`);
  `with_principal_point` moves only that. Never rebuild a camera from its `focus_distance_m()`: that
  loses a magnification of 1 or more. Accessors: `lens`,
  `pixel_pitch_m`, `focus_distance_m`, `focus_distance_from_m(reference)`, `physical_tilt`,
  `model_tilt` (calibration-rs's), `cardinal_points`, `image_distance_m` (`v0`),
  `object_distance_m` (`d`), `magnification`, `pupil_magnification`, `working_f_number`,
  `entrance_pupil_diameter_m`, `exit_pupil_diameter_m`, `sensor_plane`, `principal_point`,
  `mech_se3_projection`. Geometry: `image_of`, `object_of`, `sensor_point` (a pixel's point on the
  physical sensor, in M: the readout inverted, no distortion), `sensor_pixel` (its inverse),
  `pixel_homography` (P's normalised coordinates to pixels, exact; `PhysicalCamera` decomposes it).
- Tilt: `model_tilt_from_physical(τ, m_p)`, `physical_tilt_from_model(τ′, m_p)`: the inverse pair
  through the homography's last row; exact about one axis, about both with the camera's skew as
  the error (bounded in `tests/tilt_conversion.rs`).
- Blur (`psf`, `pupil`, `blur`, `budget`): `defocus_footprint(p, &weighting)` →
  `DefocusFootprint { centroid_offset_px, covariance_px2 }` (`sigma_px = √(tr Σ/2)`): the exit
  pupil projected from the image onto the sensor, `B u / (1 − γ·u)` over the unit disc, its moments
  in closed form for `PupilWeighting::Uniform` and by a 16 × 32 pupil rule (exact to rounding) for
  `PointSource` and `Lambertian { normal }`; `coc_m`, `coc_px` (4σ of the uniform one);
  `plane_of_best_focus()` → `FocusPlane { point, normal }` (the hinge rule);
  `depth_of_field(coc_limit_m)` (axial, the untilted disc); `airy_diameter_m(λ)` (first zero),
  `airy_sigma_m(λ)` (`0.42 λ N_w`); `blur_budget(p, &BlurSettings::new(λ).with_…)` →
  `BlurBudget` with `Σ_det = k_d² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I` px².
- Tests: the unit tests (an untilted disc, sharpness on the focus plane and the centroid's sign
  flip, the plane as the sensor's conjugate, the pupil rule against the closed form and a rule four
  times finer, the focus references against the datum form, the budget's sum, a least-squares Airy
  fit for 0.42), `tests/tilt_conversion.rs`, `tests/image_distance.rs`, and gate G25.1 (`tests/g25_1_psf_model.rs`, a pupil
  ray trace with each weighting; `g25_1_psf_model.md`).

## The blur preview (`etendue-synth::blur`, `@etendue/wasm`; P29 step 3a)

What the render would blur, without rendering, for the studio's blur control. `blur::BlurCamera`
(no longer behind `images`: only the operator and its image input are) is the camera: its
calibrated model projects, its optics blur, their pixels joined by the chief-ray Jacobian.
- `BlurCamera::psf_on_surface(px, &surface)` → `SurfacePsf { point, in_bounds, covariance_px2,
  centroid_px, fill_px }`: the footprint of the point the pixel's ray meets on the surface's
  unbounded plane, Lambertian fill, exact (the field interpolates the fill's correction).
- `BlurCamera::focus_line(&surface, n)`: the optics' `plane_of_best_focus` crossed with the
  plane, imaged by the calibrated model: the border pixels whose rays lie in the plane through the
  centre and the line (sign changes, bisected), then `n` points between, even in the undistorted
  image.
- `blur::kernel_outline(Σ, c, fill, n)`: the rim of the projective disc the operator draws
  (`shape`), offsets from the chief ray.
- The session (`etendue-wasm::blur`): a camera id and its projection frame, a flat target id and
  its frame, and a `BlurPreview { wavelength_nm, blur: CameraBlur, optics? }` (the photometric
  document's values; the blur optics by `CameraBlur::optics_for`: its own, else the scene's, else
  `optics`, of the camera's pitch). `blurField` (header `[nx, ny, w, h, σ_g]`, then `[sxx, sxy,
  syy, dx, dy, flags]` per node; flags 3 on the paper, 1 on the plane, 0 unseen), `blurKernel`
  (JSON, with `sigma_px = √(tr Σ/2 + σ_g²)` and a 64-point outline), `blurFocusLine` (33 pixels or
  none). G0.1 covers all three; a 64 × 48 field of a 1280 × 1024 camera takes about 9 ms in Node.

## `PhysicalCamera` (`optics::camera`)

`PhysicalCamera::new(lens, pixel_pitch_m, focus_distance_m, tilt, as_built)`; `as_built` supplies
`cx, cy` and the distortion. It holds a `CameraOptics`, which `optics()` returns (it does not
dereference to it: the optics' physical tilt and the pinhole's calibrated tilt stay apart). It adds the
calibration-rs bridge: `pinhole` (the derived `CameraParams`), `project`, `backproject`,
`object_pixel_m(z)`.

- The tilted-sensor homography is decomposed into calibration-rs's `K · H(τ′)`. A two-axis tilt
  with `m_p ≠ 1` is refused: its camera has a skew (the RQ decomposition's, invariant under any
  rotation of the projection frame; ADR 0012), and calibration-rs's intrinsics have none. Its
  optics and blur are still `CameraOptics`'s.
- `from_scene::resolve` turns a scene into projection frames (each physical camera at E, its
  `params` the derived pinhole, `optics` removed, attached entities re-expressed);
  `check_derived` reports stored `fx`/`fy` beyond a relative `DERIVED_TOLERANCE` (1e-9), skew
  beyond 1e-9·fx, tilt beyond 1e-9 rad.
- `optics::equivalent::thin_lens_optics(calibrated, pitch, f_number, D)` is the thin lens
  (`g = 0`, `e = 0`, so `m_p = 1`) whose physical camera has a calibration's focal length and
  tilt: `v0 = √(fx·fy)·pitch`, `d = D − v0`, `f = v0·d / (v0 + d)`, the tilt the calibration's.
  With `m_p = 1` the model tilt is the physical one and `fx = fy = v0/pitch`; the calibration's
  own aspect (`fx ≠ fy`, a few 1e-4 on real cameras) stays in its `params`, which the replay
  projects with. It is checked by building the camera back (1e-9 relative, 1e-9 rad).
- `optics::paraxial` is the reference trace the closed forms are tested against (exit pupil found
  by imaging the entrance pupil, not from the closed-form `m_p`), and the source of the section's
  ray fans.

## `head`, `rig` and `assembly`

- `Head::from_design(&HeadDesign)`; `sample(a, b)` → `Sample { visible, pixel, coc_px, airy_px,
  blur_px, lateral_m_per_px, depth_m_per_px, triangulation_rad, beam_px }`; `map(window, grid)`
  (row by row from `near`, each row from `−width/2`); `scheimpflug()` → `Setting`;
  `optimise(window, Search { grid, f_number_range, tilt_free })` → `Optimum`; `section(window,
  probes, blur_limit_px)` → `Section` (2-D traces, rays, hinge points, depth-of-field polylines,
  and the camera in 3-D as `solid`); `apply(design, setting)`.
- The optimiser's cost is the worst `blur_px` over the visible samples, or `1e6 + hidden` when
  any sample is hidden; tilts at or beyond 0.5 rad and f-numbers outside the range cost `+∞`.
  Initial steps: 0.01 rad per tilt, 2 % of the focus, 20 % of the f-number; Nelder–Mead with
  `cost_tolerance` 1e-9 and 400 iterations a run, restarted from the best point (at most 8 runs)
  until a run stops improving by a relative 1e-9.
- `rig::coverage(layout, grid, criteria)` → `Coverage { views, lit }` (u8 counts, x fastest);
  `Grid` allows 1–512 voxels per axis; `Criteria { max_blur_px: 2, wavelength_nm: 550 }` by
  default. `rig::sharpness` gives each camera's `Sharpness::{Everywhere, Nowhere, Between}`.

- `assembly::check(&RigDesign, heights)` → `Assembly { pairs, polygons }`: on the planes `z = h`
  across the rig's axis, each laser's stripe in its own camera (`StripeAt { pixel, angle_rad,
  visible, triangulation_rad, lit_columns }`, at the stripe's point nearest the principal point,
  where a radial distortion leaves the line's direction as it is) and the polygon the lines close
  (`PolygonAt { inradius_m, side_spread, centre_offset_m }`). It measures the rig a design
  expands to (its units as built when it has them). `assembly::visible_range` scans the heights at
  which every camera sees its stripe. Gate G27.1 (`g27_station_rigs.md`).

- `head` is split by responsibility: `mod.rs` (the head, `sample`, `map`, `scheimpflug`,
  `apply`), `optimise.rs`, `section.rs`, `radiometry.rs`.
- Radiometry (P22b): `Head::stripe(a, b, &Exposure)` and `stripe_map(window, grid, &Exposure)` →
  `Stripe { visible, irradiance_w_m2, pixel_fraction, pixel_power_w, signal: Signal }`;
  `summarise_stripes(stripes, exposure, target_snr)` → `StripeSummary` (dimmest and brightest
  visible points, saturated share, exposure and power for the target and for saturation).
  `Exposure { power_w, exposure_s, reflectance, sensor: SensorNoise }`; the closed forms are
  `radiometry`'s. The surface is flat, square to the central ray (it holds the plane's normal, as
  `beam_px` assumes) and Lambertian; the line is uniform (Powell); the peak pixel's share across
  the stripe is `erf(1/(√2·ω))` with `ω = ½·hypot(beam_px, blur_px)`. `Beam::radius_at` is the
  Gaussian beam radius both `sample` and the radiometry use.

Gates: G10.1–G10.3 (`g10_head_kernel.md`), G11.1–G11.3 (`g11_rigs.md`), G22b
(`g22b_radiometry.md`).

- The light table and surfaces (P24c), closed forms only, `libm` for every transcendental:
  - `radiometry::annulus`: `annulus_radiance(P, a, b) = P / (π · π(b² − a²))` (a Lambertian
    one-sided emitter); `disc_irradiance(L, R, h, ρ) = ½πL (1 − (h² + ρ² − R²) /
    √((h² + ρ² + R²)² − 4R²ρ²))` on a plane parallel to the disc at height `h`, `ρ` off its axis
    (0 at `h = 0`); `annulus_irradiance` the difference of two discs; `annulus_irradiance_on_axis`
    `πL (b²/(h² + b²) − a²/(h² + a²))`. Tests: the on-axis reduction, the light table on its axis,
    a numerical quadrature of `L ∫ cos θ cos θ′ / d² dA`, the power round trip.
  - `radiometry::lobe`: `fresnel_f0(n) = ((n − 1)/(n + 1))²`; `ggx_alpha(fwhm)` with `α² = s² /
    (√2 − 1 + s²)`, `s = sin(fwhm/4)`: GGX's facet distribution is at half its peak at
    `fwhm/4`, so the reflected lobe (twice the facet angle) at `fwhm/2`; `principled_roughness =
    √α` (Blender's Principled BSDF squares its roughness). The mapping matches the facet
    distribution's half width, not the reflected radiance's, which at normal incidence also
    carries `1/cos 2θ` (3.5 % at the half width of a 30° lobe). Tests: the distribution at half
    its peak at a quarter of the FWHM, `F0(1.5) = 0.04`, narrow lobes linear in their width.
    `ggx_reflection(α, n, l, v, normal)` is that interface's reflection BRDF (`F·D·G₁G₁/(4 cos θₗ
    cos θᵥ)`, zero for a polished face): the laser compositor's top-face return on an anti-glare
    cover; its cosine-weighted integral is `F` within 3 %.
  - `radiometry::material`: how a target's surface reflects one light into one viewer, for the studio's
    material view (the wasm `surfaceReflection`): the print through its interface (reciprocal: one
    direction's `1 − R(θᵢ)` in place of the diffuse mean), the mirror lobe widened by the light's size
    in quadrature, films on either (`etendue-radiometry`'s `polarization`: a field reflected as a vector
    in space, linear polarisation, dielectric faces), the degree of linear polarisation from four
    analysers. Tests: films along s and p, Brewster's angle, the crossed films' leak in closed form,
    reciprocity, energy.
  - `radiometry::annulus_taper` (P27): the annulus with soft edges, its radiance `L·t(r)` rising
    over a width from each edge as a raised cosine. `tapered_annulus_area` is `2π ∫ t r dr` in
    closed form, `tapered_annulus_radiance(P, a, b, [w_in, w_out]) = P / (π · A_eff)`;
    `tapered_annulus_irradiance` is `disc_irradiance` averaged over the outer ramp less the same
    over the inner one, weighted by the ramp's slope (Gauss–Legendre, 16 panels of 8 nodes), and
    with zero widths `annulus_irradiance` bit for bit. Tests: that identity, the area against the
    profile's integral, a two-dimensional quadrature, calib-light's exported power.
    `disc_irradiance_at`, `annulus_irradiance_at` and `tapered_annulus_irradiance_at` take the
    element's true normal (ADR 0013, C1): on the whole circle `(−n_z)·E_∥ − 2πLR²ρh n_u/(S(A+S))`,
    where the element's horizon cuts the disc the arc's three closed integrals and the chord's
    angle; bit for bit the parallel forms when the normal is exactly `−z`. Tests: that identity,
    a brute-force quadrature with the cosine clipped (36 cases, tilts 0–60°, worst 1.2e-7, gate
    1e-4), the cosine law on the axis, continuity where the horizon starts to cut.
  - G24.1, G24.3 and G27.2 (`g24_1_annulus_irradiance.md`, `g24_3_cover.md`, `g27_2_soft_table.md`) render them.
  - `radiometry::mirror` (P27): the mirror-footprint glare criterion of one view. The pupil `C`
    mirrored in the cover's top face to `C′`; the visible pattern (the image border
    back-projected onto the plane through the view's pixel rays, `CameraModel`'s in etendue,
    distortion included, clipped to the
    pattern's rectangle; `field_on_plane`) mapped through `C′` onto the light's plane,
    `S = C′ + (P − C′)·h_C′/(h_C′ − h_P)` (`MirrorMap`, clipped to where that map is defined);
    the footprint's overlap with the light (`EmitterShape`: an annulus's exact disc∩polygon area,
    or a rectangle by Sutherland–Hodgman; `polygon`), whether a hard edge lies in it, the
    azimuths it covers. Over an image grid: the mirrored radiance `L_m = R(θ)·L(S)` (`fresnel`:
    unpolarised Fresnel with `sqrt` only), the print's `L_w`, `L_b` under the light's irradiance
    (exact at the target's true normal, the part below its horizon cut off:
    `tapered_annulus_irradiance_at`, a rectangle by `polygon_irradiance`; on a node lattice
    interpolated bilinearly), the print under a cover by Saunderson's correction
    (`PrintTransfer`), the gradient `|∇L_m|·pitch/(L_w + L_m)` and the contrast
    `(L_w + L_m)/(L_b + L_m)`. Three tiers (`Tiers`); `Glare` carries the footprint, the overlap
    pieces and, on request, the veil grid. Tests: `2P − C` for a level view, the mirrored axis
    at `h·tan 2α` for a tilt, Fresnel at 0, 45, 60° and Brewster, the hemispherical means, the
    contrast at the centre in closed form, power independence, random views against the
    geometry; with a uniform ambient (`Options::ambient_radiance`, P28: `ρ·L_a` more on the white
    and the black, `R(θ)·L_a` more veil, tier 1 and the gradient untouched; `tests_ambient`). Its
    scene side (lights, prints, pitches, the scene's ambient, a scenario's views and summary) is
    `etendue-synth::glare`, run by `etendue glare` and the wasm `mirrorGlare`.
  - `radiometry::radiosity` (P28): the light of a scene's enclosure (`EnclosureSpec`: a box with
    its origin at the centre of the floor, six named faces, each matte of a reflectance below 1
    or open). `BoxCavity` and `RectEmitter`s (one-sided Lambertian rectangles: the strips) in
    the box's frame; each face cut into equal rectangles (`grid`); view factors between them in
    closed form (`form_factor`: the fourth difference of a primitive for parallel and for
    perpendicular rectangles; a cube's 0.199825 and 0.200044, unit row sums to 1e-12,
    reciprocity to 1e-15); the direct light exact at a point (`polygon_irradiance`'s contour sum:
    Lambert's formula with the polygon cut at the element's horizon) and averaged over a patch by a quadrature refined
    towards the strip (`direct`); `B ← ρ(E + F B)` by Jacobi sweeps, stopped at the bound
    `ρ/(1 − ρ)·‖ΔB‖∞ ≤ 1e-10·‖B‖∞`. `Radiosity` gives a patch's radiance, the irradiance of an
    element inside (direct and from the walls), the wall's radiance at a point by a final
    gather, and what a ray meets (a wall patch, a strip's front, an opening). Exact for any
    arrangement in a closed box of one reflectance: the area-weighted mean radiance
    `Φρ/(πA(1 − ρ))`. No occluders, piecewise-constant walls. Its scene side is
    `etendue-synth::cell` (`setup_cell`, then `CellSetup::solve`, or `solve_cell`: the enclosure
    and the `area` lights at their poses; other lights are named as left out; two equal set-ups
    solve alike, so a caller keeps a solve until its set-up changes). G28.2
    (`g28_2_enclosure.md`) renders it.
  - The glare criterion's surroundings (P30): `mirror::evaluate_in` takes a `Surround` (the
    irradiance it puts on the print and the radiance it sends along the mirrored ray), which
    enters tier 3 as the ambient light does (white and black gain `ρE/π`, the veil `R(θ)·L`;
    tiers 1 and 2 untouched); `evaluate` is `evaluate_in` without one, bit for bit
    (`tests_surround`). `etendue-synth::glare::view_in_cell` passes an enclosure's walls.
  - `etendue-synth::films` (feature `images`, ADR 0016): what polarising films on the lights and on
    a camera make of a render without them, per canonical pixel, from the render's two branches
    (seen, and mirrored in a cover) and its depth. Checked against Mitsuba 3
    (`polarising_films.md`).
  - `etendue-synth::light_field` (P30): a scene's light field at a pose, per camera and planar
    target, from every light the models describe: the direct light of the glare criterion's
    emitters (annulus, area), the walls of a solved enclosure (`WallLight`: their irradiance
    exact on an `n × n` lattice over the pattern and bilinear between, the wall radiance along
    a ray by `Radiosity::seen`, 0 outside the box) and the scene's ambient. It gives the target's
    irradiance (direct, walls, ambient) over the lattice points in view, the veil mirrored in the
    cover (the strips' mirror images, the walls', the ambient's) and the print's white and black
    toward the camera through the cover over the image cells that see the pattern, hence the
    contrast with the veil; each as min, median, max (`Spread`). Left out (`LeftOut`): lights of
    other shapes, and the walls' bounce of anything but `area` lights; nothing shades anything
    (the empty cell's light, an upper bound). Tests: on G28.2's `level` card the lattice is the
    solve's irradiance to 1e-9 and G28.2's recorded 4.94659 W/m²; without an enclosure the glare
    view is `evaluate`'s bit for bit and the light field's contrast the criterion's to 1e-12. The
    wasm session keeps the last solve (`solveCell`) and counts the walls only when it is the
    scene's at the frames given (G0.1 probes it).

## The camera equation (`photometry`, P24c)

- `irradiance_per_radiance(camera, pixel)`: the sensor irradiance per unit scene radiance (sr),
  in image space: the exit pupil (diameter `m_p·f/N`, at `cardinal_points().exit_pupil`) seen
  from `sensor_point(pixel)`, `pupil_solid_angle_sr(D′, ρ, cos θ_p) · cos θ_s` (`radiometry`'s
  solid angle; obliquity at the pupil and at the sensor). On the axis, untilted, it is
  `π / (4 N_w²)` with `working_f_number`; tilted, times `n_z = cos τ`.
- `relative_illumination(camera, pixel)`: the ratio to the principal point's. cos⁴ of the
  image-side angle untilted (`tan θ′ = tan θ / m_p`); tilted, it can exceed 1 slightly near the
  axis on the side nearer the lens.
- `electrons_per_radiance_s(camera, &SensorNoise, λ, T)`: one second of `radiometry::signal` at
  the principal point (no dark current).
- No transcendentals (only `sqrt`), no entropy: it compiles into the wasm build unchanged, though
  `@etendue/wasm` does not call it.
- It agrees with the P22b chain (object space: footprint `(R/f_x)²` under the entrance pupil's
  solid angle) on the axis to 1e-12 untilted; P22b leaves out a tilted sensor's `cos τ`.

Gate: G24.2 (`g24_2_camera_equation.md`).

## The laser line (`laser`, `scene`)

- `LaserEntity { pose, fan_half_angle, fan_length, wavelength_nm, beam_waist_m,
  waist_distance_m }`: fan in local `x = 0`, central ray +z, a ray at fan angle φ has local
  direction `(0, sin φ, cos φ)`. `TargetEntity { pose, width, height }`: a rectangle in local
  `z = 0`, normal +z; `MeshTarget { pose, mesh: TriMesh }`. Poses are `world_se3_self`.
- `LaserPlane::from_entity` (world frame: `origin`, `normal` = local +x, `central` = +z,
  `in_plane` = +y, `half_angle`, `length`); `signed_distance`, `fan_angle_of`, `radius_of`,
  `contains_in_extent` (angle and radius, with a 1e-9 tolerance).
- `WidthModel::width_at(distance_m)` returns the full `1/e²` diameter; `GaussianBeamWidth::new(w0,
  λ)`, `from_laser`, `with_waist_distance(d0)`. The trait is the hook for a measured width table.
- `stripe_on_target(plane, target, width_model, samples)`: plane ∩ plane, Liang–Barsky clip to the
  fan's angular half-planes and radius, clip to the rectangle, sample (`StripeSample { point,
  distance_from_laser_m, width_m }`). `stripe_segments_on_mesh` cuts per triangle;
  `stripe_on_cylinder` handles the PuzzlePole (used by `etendue-synth::laser`).
- `laser::cover`: a line on a target under a clear cover, in the target frame (pattern on
  `z = 0`, cover to `z = t`). `refract_to_pattern(cover, entry, direction)` is closed form
  (`P = E + t·u∥/√(n² − |u∥|²) − t·ẑ`); `laser_entry_point(cover, apex, pattern)` is
  calibration-rs's exit point with the apex for the camera. `+ − × ÷` and `sqrt` only. They are
  calibration-rs's `cover_refract_to_pattern` and `cover_laser_entry_point` (1.5.0), in etendue's
  frames (used by `etendue-synth::laser_cover` and the laser compositor); `etendue calibrate`'s
  `pattern` closed loop (G5.3) checks the two agree.

## Tests that guard the models

| Test | Guards |
|---|---|
| `crates/etendue-optics/tests/g25_1_psf_model.rs` | the defocus footprint (σ, centroid; uniform, point-source and Lambertian pupils) and the plane of best focus against a pupil ray trace (G25.1) |
| `crates/etendue-optics/tests/tilt_conversion.rs` | calibrated against physical tilt: exact about one axis, the skew bound about both |
| `crates/etendue-optics/tests/image_distance.rs` | a camera from its image distance against the one from its focus distance; the pixel homography against a paraxial trace |
| `crates/etendue-core/tests/camera_frames.rs` | `PhysicalCamera` vs the paraxial trace (25 cases), the thin-lens limit, refocusing (G9.4) |
| `crates/etendue-core/tests/resolve_scene.rs` | `from_scene::resolve`: projection frames, attached entities, idempotence |
| `crates/etendue-core/tests/head.rs` | the Scheimpflug setting and hinge rule, the optimiser on a thin window, depth-of-field polylines, `solid` (G10.2, G10.3) |
| `crates/etendue-core/tests/radiometry.rs` | the stripe radiometry against hand calculations, its scaling, the summary's recommendations (G22b) |
| `crates/etendue-core/tests/photometry.rs` | the camera equation: paraxial `π/(4N_w²)` on the axis, the P22b chain for a patch on the axis, cos⁴ of the image-side angle untilted, the object-space étendue from the back-projection tilted (`m_p = 1`), sensor points on the image-side chief rays |
| `crates/etendue-core/tests/assembly.rs` | the nominal inspection rings (`examples/library/rigs/ring6_laser.json` and the long-range `ring6_laser_long.json`): stripes along the image rows, a regular hexagon around the axis, visible over the working range (G27.1); the long ring's plane of best focus on its laser plane, its blur and field |
| `crates/etendue-core/tests/rig_coverage.rs` | two-view volume against the analytic frusta (G11.2), sharp ranges |
| `solver::nelder_mead` unit tests | the minimiser on its test functions |
