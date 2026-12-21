# Synthetic images

Analytic ground truth tests a calibration on perfect observations. Real calibrations start from
images, and the image step (rendering, the sensor, the corner detector) adds errors of its own.
Synthetic images with exact ground truth measure that step: a corner found in a rendered image can
be compared with the pixel it must be at. For that comparison to mean anything, the images must
follow the camera model exactly, down to a hundredth of a pixel. This page explains how etendue
gets there, and what it does not model.

## Render a pinhole, then remap

No renderer can express calibration-rs's camera model: Blender's cameras have no distortion
stage, no skew and no tilted sensor. etendue therefore renders every view with a **canonical
camera**, a plain pinhole, and bends the result into the real camera afterwards:

- **The canonical camera** has square pixels, no skew, no distortion and its principal point at
  the image centre. Its field of view is the symmetric one that contains every ray of the target
  camera's image (scanned every 8 pixels, the border included), widened by 2 %. Its focal length
  is $s \cdot \max(f_x, f_y)$, with $s$ the supersampling (`--supersample`).
- **The remap table** gives, for every pixel $\mathbf{u}$ of the target camera, where to read the
  canonical image:

$$
\mathbf{u}_{\text{render}} = \text{canonical.project}\big(\text{target.backproject}(\mathbf{u})\big).
$$

Both calls are calibration-rs's own, so the table inherits the target model exactly: every
distortion model, skew, principal point and Scheimpflug tilt. Each output pixel averages the
canonical image over its own footprint with a $\lceil s\rceil \times \lceil s\rceil$ box filter,
the footprint taken from the table's finite differences.

Over 10 000 random pixels of each supported camera model, projecting a back-projected pixel
returns to within $10^{-12}$ px; stored as 32-bit floats the table is exact to $1.3\times10^{-4}$ px.

## Where a pixel is

Which coordinate names the centre of pixel $i$, $i$ or $i + \tfrac12$, is a convention that must
agree between the ground truth, the renderer and the detector, or every corner is off by half a
pixel. etendue uses the **integer** convention: pixel $i$ is centred at coordinate $i$, so an
image $W$ pixels wide spans $[-\tfrac12, W - \tfrac12]$. This is the convention of OpenCV and of
the chess-corners detector, and `gt.json` records it (`pixel_centre`).

It was checked by rendering small glowing spheres at known points and measuring the brightness
centroid of each image: the centroids are within 0.003 px of the analytic projection in Blender
and 0.005 px in the studio's renderer, with a mean bias below 0.001 px. There is no half-pixel
slip anywhere in the pipeline.

## Ground truth

The ground truth (`gt.json`) is each target point projected through the camera's calibration-rs
model from its projection centre, the entrance pupil, with the visibility tests of
[Ground truth and closed-loop calibration](closed_loop.md). A target under a transparent **cover** is seen through it: a
point of the pattern appears where its ray leaves the cover, refracted at the top face. That
point is calibration-rs's own (`TargetCover::exit_point`, the model calibration-rs fits a cover
with), and the pixel is its projection. `gt.json` records the cover (`target.cover`: its
`thickness_m` and `refractive_index`) and keeps the pattern's points, on the pattern under the
glass. Hidden points are tested along the ray in air. A laser stripe follows the cover's
`laser_scatter` (`target.laser_scatter` in `gt.json`): under a clear cover it is on the pattern,
lit by rays refracted from the laser's apex (`lasers[].camera_apexes`) and seen through the
cover like any other point; on an anti-glare cover it is on the top face, seen directly
([Rendering](../rendering.md#laser-images)).

A 1.6 mm cover of index 1.5 moves a point by about 0.6 mm of the target at 45° incidence, a few
pixels at typical working distances. Renders of covered dots agree with these pixels within
0.05 px up to 50° incidence (gate G24.3).

## The sensor model

Without a sensor model, `etendue render` writes sRGB images scaled by `--exposure`. With
`--sensor`, each image goes through a linear camera sensor after EMVA 1288, per pixel:

1. linear scene radiance → a mono response (`rgb_weights`, Rec. 709 luminance by default);
2. × `electrons_per_unit` (exposure time, aperture and quantum efficiency in one number) × a fixed
   per-pixel gain (photo-response non-uniformity, `prnu`) + `dark_electrons`;
3. Poisson shot noise on that mean, plus Gaussian read noise (`read_noise_electrons`);
4. clipped to `full_well_electrons`;
5. × the conversion gain `gain_dn_per_electron` + `black_level_dn`, rounded and clipped to `bits`.

The images are raw mono PNGs (8-bit, or 16-bit for deeper sensors). Every random draw is seeded:
the gain pattern by the sensor's `seed`, temporal noise by the seed and the image's index, so a
dataset re-renders bit for bit. The photon-transfer method (variance against mean over flat
fields) recovers the configured conversion gain to 0.4 %.

## How accurate are detected corners

On noise-free renders of a chessboard (five poses, 315 corners), against the analytic ground
truth:

- **Rendering converges** at $s \ge 4$: beyond it, the error stops changing.
- **What remains is the detector's.** chess-corners' Radon detector is 0.032 px RMS from the
  truth at $s = 4$ on linear images; its ChESS refiners are 0.07–0.19 px. On an exact,
  renderer-free image of the same board they are about as far off (0.046 px for Radon), so the
  renderer adds nothing measurable.
- In the full image loop (24 views of two cameras), the detector finds every view, labels all
  2592 corners correctly, and lands 0.058 px RMS from the truth. The calibration that follows is
  about as good as one from the exact corners with white noise of that size, so the detector adds noise,
  not bias (see [Ground truth and closed-loop calibration](closed_loop.md)).

Laser images are made differently, from the render's depth, normals and colours; see [Laser line
and stripe](../laser.md#laser-images).

## Blur

A pinhole render is sharp everywhere. A photometric render (`--photometric`) whose document has a
`blur` entry for a camera, or a replay whose cell has a `blur` section, blurs that camera's images
with its defocus and diffraction: per pixel, the defocus footprint of the scene point its chief
ray meets, convolved with the Airy Gaussian and the camera's floor σ, applied to the remapped
linear image before the sensor model. The model, which point each pixel takes at which depth, and
the operator's accuracy are in [Defocus and the blur budget](blur.md#blur-in-the-images).

```json
"blur": {
  "cam_left": {
    "optics": { "sensor": { "pixel_pitch_m": 5.86e-6 },
                "lens": { "focal_length_m": 0.0125, "f_number": 8, "entrance_pupil_m": 0.00707 },
                "focus_distance_m": 0.3, "tilt_rad": [0.12, 0.0] },
    "floor_sigma_px": 0.3
  }
}
```

The optics are the camera's own: the lens, its pupils (a pupil magnification $m_p$ puts the
entrance pupil $e = f(1 - 1/m_p)$ in front of H, 7.07 mm for 2.3 here; see
[Physical cameras](../physical_cameras.md)), where it is focused (from the image plane) and the
sensor's **physical** tilt. A camera's projection stays its calibrated model; the
optics give only its blur. A camera without an entry is rendered sharp, and a document without
`blur` renders exactly as before, byte for byte.

What it models, and what not:
- **Modelled:** geometric defocus for an ideal lens of any pupil magnification behind any sensor
  tilt, with the pupil filled as a Lambertian target fills it (gate G25.1 checks the footprint
  against a ray trace, G25.2 the image against the exact one); diffraction as its best-fit
  Gaussian; a per-camera floor.
- **Approximated:** what the target does not cover takes its depth from the render's depth pass,
  one depth per pixel: each pixel's light spreads with the blur of the depth it sees, so at an edge
  between near and far each side spreads its own light with its own blur, over the edge too. The
  near side hiding part of the pupil from the far side's points by the edge (partial occlusion) is
  not modelled. A mirror image in a cover over the target and anything seen through the cover are
  blurred at the target's depth.
- **Not modelled:** aberrations (they belong in the floor, measured), vignetting of the
  footprint by the lens's barrel, chromatic effects, and a blur-dependent shift of the feature
  centres beyond the ideal footprint's centroid: calibration-rs can estimate one per camera (its
  blur-shift model); on ideal optics it estimates a small one, within gate G25.6's 0.02 px per px
  of σ (the tilted footprint's centroid and what the detector makes of its shape), so a replay's
  shift is whatever the ideal footprint and the detector make of it, not a real lens's.

The auto exposure is set on the sharp images: blur keeps the light, so it moves only the
brightest pixels a little.

## Assumptions and limits

- **Pinhole sharpness by default.** Without a `blur` entry the renders have no defocus and no
  diffraction (see [Blur](#blur)); there is never motion blur. The pixel's own area comes from
  the box remap of the supersampled render (with the bilinear reads' $1/(6s^2)$ px² on top).
- **No vignetting by default, no chromatic aberration, no rolling shutter.** A photometric
  sensor (`--photometric`) adds the geometric falloff of [The camera equation](photometry.md).
- **The scene is what Blender renders**: path-traced with a fixed seed and lit by the scene's
  lights and a uniform environment (`--ambient`). On the CPU (`--cpu`) a render repeats bit for
  bit; on the GPU, repeated renders differ by about $10^{-8}$ of the radiance on average (a few
  pixels by up to 1.8 DN of 240 at the closed loop's settings). Do not mix devices in one dataset.
- **A mono sensor.** Colour is folded into one response; there is no Bayer pattern or
  demosaicking.
- **Covers.** A cover is one flat, parallel slab in optical contact with the pattern, of one
  refractive index (no dispersion). Illumination through it is path traced: a pattern under a
  cover lit by small lights converges slowly (see [Rendering](../rendering.md#light-tables-surfaces-and-covers)).

API: `etendue-synth` `remap` (`CanonicalCamera`, `remap_lut`), `sensor` (`SensorModel`), `blur`;
`etendue render`; see [Rendering](../rendering.md) for the commands.

**References:** [EMVA 1288](../references.md#emva1288); [Blender Cycles](../references.md#cycles).
