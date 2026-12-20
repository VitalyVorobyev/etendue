# etendue-radiometry

The light transport and readout of [etendue](https://github.com/VitalyVorobyev/etendue): one home
for the closed forms that take light from a source to a pixel's electrons, shared by etendue and
the light-design tools of its ecosystem (ADR 0013).

It depends on `nalgebra` 0.34 and `libm` only (serde behind the `serde` feature). It takes points,
normals and plain parameters, never a scene document. Every transcendental goes through `libm` and
every sum has a fixed order, so a wasm build matches the native one bit for bit. Units are SI
(metres, watts, seconds; wavelengths in metres, except `qe_at`'s curve in nm).

## Find a function by task

**Irradiance on a surface element** (a point `p` and its unit normal, in the source's frame; the
part of the source below the element's horizon is cut off):

| Source | Element of any orientation | Element parallel to the source |
|---|---|---|
| Lambertian disc | `disc_irradiance_at` | `disc_irradiance` |
| Lambertian annulus | `annulus_irradiance_at` | `annulus_irradiance`, `annulus_irradiance_on_axis` |
| Annulus with raised-cosine edges | `tapered_annulus_irradiance_at` | `tapered_annulus_irradiance` |
| Lambertian polygon (any simple n-gon, one-sided) | `polygon_irradiance` | |
| Point source of given intensity | `point_irradiance` | |
| LED with a cosine-power beam | `cosine_power_irradiance` (`cosine_power_exponent` from the FWHM, `cosine_power_intensity`) | |
| A matte box lit by strips | `solve_radiosity`, then `Radiosity::irradiance` | |

Radiance from power: `annulus_radiance`, `tapered_annulus_radiance` (`tapered_annulus_area`),
`lambertian_radiance`; a soft edge's profile: `taper_profile`, `raised_cosine_ramp`.

**Ink under a cover** (the print's radiance over `ρE/π`): `PrintTransfer::covered(n)` (bonded,
Saunderson), `PrintTransfer::air_gap(n)`, `PrintTransfer::bare()`, each `.with_front(n_front)`
(the print's glossy film) and `.with_absorption(alpha_per_m, thickness_m)`; where refraction moves
the pattern seen through the cover: `cover_refraction_shift`.

**Reflection at an interface**: `fresnel_reflectance` (unpolarised), `fresnel_reflectance_sp`,
`fresnel_amplitudes_sp` (signed), `fresnel_hemispherical_reflectance`,
`fresnel_internal_reflectance`, `fresnel_f0`, a conductor's `fresnel_conductor_sp`; a rough face's
GGX lobe: `ggx_alpha` (from the FWHM), `principled_roughness`, `ggx_ndf`, `smith_g1`,
`ggx_reflection`.

**A camera's mirror image of a light in a cover** (the glare criterion): `Plane`, `MirrorMap`,
`field_on_plane`, `EmitterShape`, `evaluate_glare` and `evaluate_glare_in` with a `RayView` (the
camera as its pixel rays, so any camera model drives it); plane polygons: `polygon_area`,
`clip_convex`, `clip_half_plane`, `polygon_disc_area`, `polygon_contains`, `polygon_radius_range`.

**From radiance to electrons** (the camera equation): `sensor_irradiance_per_radiance`,
`paraxial_irradiance_per_radiance`, `relative_illumination`, `electrons_per_radiance_s`,
`pupil_solid_angle_sr`, `photon_energy_j`, `qe_at` and `curve_at` (a tabulated curve).

**Readout**: `signal` (electrons, noise, SNR, saturation with a `SensorNoise`), its inverses
`exposure_for_snr`, `signal_for_snr`, `saturating_exposure_s`; EMVA 1288's mean and variance in
electrons and DN with a `Readout` (`readout`, `Readout::full_well_gain`) and one exposure's
digitisation (`Readout::digitise`). Random draws (shot and read noise, PRNU) stay with the
caller.

**A laser stripe**: `line_density_w_per_m`, `gaussian_peak_w_per_m2`, `pixel_fraction`.

## Use

**nalgebra.** The API's points, vectors and isometries are `nalgebra` 0.34 types. Use the same
`nalgebra` 0.34 in your crate: a second, semver-incompatible `nalgebra` makes them different
types. A `nalgebra` bump is a breaking release of this crate.

**Stability.** Everything public is exported from the crate root; types that may grow are
`#[non_exhaustive]` and built with their constructors. Pin an exact etendue release.
