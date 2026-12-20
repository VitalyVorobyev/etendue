# etendue-radiometry

The light transport and readout of [etendue](https://github.com/VitalyVorobyev/etendue): one home
for the closed forms that take light from a source to a pixel's electrons, shared by etendue and
the light-design tools of its ecosystem (ADR 0013).

- **A pixel's signal**: a Lambertian surface's radiance, the entrance pupil's solid angle,
  photons to electrons with dark current, shot and read noise and the full well, and the exposure
  for a target SNR or for saturation; a laser stripe's line density and Gaussian peak.
- **Fresnel and a print under a cover**: unpolarised Fresnel reflectance, its hemispherical and
  internal averages, and the radiance of a diffuse print under a clear cover in optical contact
  (Saunderson); the GGX roughness and BRDF of a specular lobe.
- **Lambertian annuli**: radiance from power, the irradiance of a disc or an annulus on a parallel
  surface element, with hard or raised-cosine edges, all in closed form or exact quadrature.
- **The radiosity of a matte box** lit by rectangular strips: exact view factors, a solve with a
  stated error bound, wall radiance, the irradiance of an element inside, what a ray sees.
- **The mirror criterion**: where a camera sees a light mirrored in a target's clear cover, and
  what the veil does to the print's contrast. The camera enters as its pixel rays, so any camera
  model can drive it.

It depends on `nalgebra` 0.34 and `libm` only (serde behind the `serde` feature). It takes points,
normals and plain parameters, never a scene document. Every transcendental goes through `libm` and
every sum has a fixed order, so a wasm build matches the native one bit for bit. Units are SI.

**nalgebra.** The API's points, vectors and isometries are `nalgebra` 0.34 types. Use the same
`nalgebra` 0.34 in your crate: a second, semver-incompatible `nalgebra` makes them different
types. A `nalgebra` bump is a breaking release of this crate.

**Stability.** Everything public is exported from the crate root. Pin an exact etendue release.
