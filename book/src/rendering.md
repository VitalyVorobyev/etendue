# Rendering

`etendue render`, and **Generate** in the studio's **Evaluate** workspace,
render every capture with
[Blender](https://www.blender.org)'s Cycles path tracer. Blender only ever renders an ideal
pinhole camera; etendue maps that render onto the real camera model itself. Rendering needs
Blender 5.2 ([Installation](installation.md#blender)); everything else works without it.

The model behind each step is in [Synthetic images](models/synthetic_images.md).

## How an image is made

1. **The render camera.** For each camera, etendue picks a pinhole that sees every ray of the
   real camera, with a small margin, and whose focal length is `supersample × max(fx, fy)`.
2. **The render job.** The robot's link meshes, the scene's parts, the targets (as printed
   geometry, not a texture), the lights and the render cameras go to Blender with the pose of
   every frame at every capture (`job.json`). Blender renders each capture to a multilayer EXR in
   `exr/<camera>/`: linear, with depth and object-index passes (and normal and albedo passes when
   a laser is imaged). The render seed is fixed.
3. **The remap.** For every pixel of the real camera, etendue computes where its ray lands in the
   render, through the full camera model (distortion, Scheimpflug tilt), and resamples the EXR
   there, averaging over the pixel's footprint. Distortion is applied here, exactly, with the
   same model as the ground truth.
4. **The blur**, for a camera with a `blur` entry in the photometric document: each pixel's
   defocus and diffraction, in linear radiance, on the remapped image ([Blur](#blur) below).
5. **The sensor.** Without a sensor, the linear image is scaled by `--exposure` and written as an
   8-bit sRGB PNG. With a sensor (`--photometric`, or a hand-set `--sensor` model), it becomes a
   raw mono image (8- or 16-bit PNG) with noise and quantisation.

A camera pixel's centre is at integer coordinates: pixel `i` spans `[i − ½, i + ½]`. This is the
convention of calibration-rs and chess-corners, and the ground truth uses it too.

Without a `blur` entry the rendered images have no defocus blur: the render is as sharp as an
ideal pinhole. They have lens falloff only with a photometric sensor. Inside the studio's
**Library** workspace, **Head Designer** and **Rig Designer** model blur analytically
([Defocus and the blur budget](models/blur.md)).

## Choosing the render settings

| Goal | Settings |
|---|---|
| A quick look | `--supersample 1 --samples 64` (the defaults are `--supersample 2 --samples 64`) |
| Corner-accurate images for calibration | `--supersample 4 --samples 16 --photometric <file>` (or `--sensor <file>`) |
| Images that are bit-identical between runs | add `--cpu` |

- **Supersampling** renders `s × s` render pixels per camera pixel at the image centre. At 4,
  detected corner positions stop changing with supersampling; below it they carry rendering
  error. The render time grows with `s²`. The default is 2: at 1 each camera pixel blends
  neighbouring render pixels that its neighbours share, so the render's own noise is correlated
  across pixels, where a real camera's is white; at 2 it is nearly white.
- **Samples** are per render pixel, so at `--supersample 4`, 16 samples is 256 per camera pixel.
- **Linear images for calibration.** Detectors are more accurate on linear intensities than on
  sRGB-encoded ones: use a sensor model, even a noise-free one, for images meant for calibration.
- **`--cpu`** gives bit-identical images between runs; GPU renders can differ in the last bits.
- **`--ambient`** lights the scene with a uniform white environment of that radiance. Without
  it, a photometric render (`--photometric`) takes the scene's own `ambient` light (none: 0),
  and a picture render uses 1. Set it to 0 to light the scene with its own lights only.
- **`--camera`** renders only the cameras you name.

In the studio the same settings are **Samples**, **Supersampling**, **Sensor model**,
**Cameras** and **Render on the CPU** ([The studio](studio.md#generate-a-dataset)).

## Photometric sensor

With `--photometric photometric.json`, etendue turns the render's radiance into digital numbers the
way the camera would: through the lens's aperture and transmission, the falloff across the field,
a library sensor's pixel, quantum efficiency, full well, read noise and dark current, and an
exposure time. The model is [The camera equation](models/photometry.md). Every rendered camera
needs physical optics (`optics` in the scene: focal length, f-number, focus distance), and the
sensor's pixel pitch must be the camera's.

```json
{
  "sensor": "library/sensors/imx174.json",
  "wavelength_nm": 550,
  "lens_transmission": 0.9,
  "exposure": { "type": "auto", "fill": 0.7, "min_s": 1e-5, "max_s": 0.1 },
  "prnu": 0.01,
  "seed": 1
}
```

| Field | Default | Meaning |
|---|---|---|
| `sensor` | — | A library item file holding a sensor, relative to this document, or the sensor itself (`pixel_pitch_m`, `well_depth_e`, `read_noise_e`, `peak_qe` or `qe_curve`, `dark_current_e_per_s`). It needs a full well and a QE; a missing read noise or dark current counts as 0. |
| `wavelength_nm` | — | The wavelength the scene is lit at: the QE and the photon energy come from it (one wavelength). |
| `lens_transmission` | 1 | The lens's transmission, in (0, 1]. |
| `exposure` | — | `{"type": "fixed", "exposure_s": …}`, or `{"type": "auto", "fill": 0.7, "min_s": …, "max_s": …}`: the exposure at which the 99.9th percentile of the camera's pixels over the whole run reaches `fill` of the full well, clamped to the range. |
| `bits` | 12 | ADC bit depth, 1–16. |
| `gain_dn_per_electron` | full scale | Conversion gain; by default the full well reaches the top code, `(2^bits − 1 − black_level_dn) / well_depth_e`. |
| `black_level_dn`, `prnu`, `rgb_weights`, `seed` | 0, 0, Rec. 709, 0 | As in the sensor model below. |

One exposure serves each camera for the whole run, as in a real fixed-exposure capture: with
`auto`, etendue reads every image of the camera before it exposes any. The images are multiplied
by the falloff and exposed through the sensor model below, built from the parts. Laser images use
their camera's exposure.

`photometric_report.json` in the output directory records, per camera, the exposure and whether
an automatic one was clamped, the radiance it was set from, the QE, the working f-number, the
electrons per second per unit radiance on the axis, the darkest falloff, the sensor model's
`electrons_per_unit`, dark electrons and gain, and the share of pixels that fill the well.
Its JSON Schema is `schemas/photometric_report.schema.json`; the document's is
`schemas/photometric.schema.json`.

The render's radiance is absolute when the scene's lights are: with `--ambient A` (or a scene
`ambient` of `A`) and no other lights, a camera that sees only the environment images the radiance `A` W/(m²·sr).

### Blur

`blur` in the photometric document blurs the cameras it names, by camera id:

```json
"blur": {
  "cam": {
    "optics": { "sensor": { "pixel_pitch_m": 5.86e-6 },
                "lens": { "focal_length_m": 0.025, "f_number": 4 },
                "focus_distance_m": 0.5 },
    "floor_sigma_px": 0
  }
}
```

| Field | Default | Meaning |
|---|---|---|
| `optics` | the camera's | The optics of the blur as in a scene camera (`OpticsSpec`): its lens and pupils, its focus distance from the image plane and the sensor's physical tilt. By default the camera's own (its scene's, else the photometric document's `optics`); given here, they replace them for the blur only, and their pixel pitch must be the camera's (another is refused). The projection stays the scene camera's model. |
| `floor_sigma_px` | 0 | A Gaussian σ (px) beyond defocus and diffraction, in quadrature with the Airy σ at `wavelength_nm`. |
| `margin_px` | 32 | How far beyond the frame the render reaches for the light the blur brings into it (px). A blur that could reach farther is refused before the render: the flat targets by their planes, everything else at infinity, which bounds every surface beyond half the focus distance (behind the focus the footprint grows toward its limit at infinity; in front of it, down to half the focus distance, it stays under that limit). A nearer surface is checked after the render, by its depth pass. The refusal names the margin needed. |

Each pixel is blurred by its defocus footprint and the Gaussian, in linear radiance, on the
remapped image and before the sensor: the model, which depth each pixel takes and the operator's
accuracy are in [Defocus and the blur budget](models/blur.md#blur-in-the-images). The blur is
drawn at the render's sub-pixels, so its accuracy and its cost follow `--supersample` (a replay's
cell defaults to 4):

| Supersampling | Error, % of the contrast | Blur time per 720×540 image |
|---|---|---|
| 1 | 6.0 | 0.20 s |
| 2 | 1.09 | 0.53 s |
| 4 | 0.31 | 1.60 s |

The error is the largest difference from the exact image over σ 0.5–4 px and the whole frame
(etendue asks for 0.5 %); the time is the operator's alone, on 12 threads. The exposure
is set on the sharp images. A document without `blur` renders as before, byte for byte.

## Light tables, surfaces and covers

A scene's photometry ([Surface optics](scenes.md#surface-optics)) goes into the render as follows.
A scene without annular lights or target surfaces renders exactly as before.

- **An annular light** (a light table or calibration station) has three kinds:
  - `flat` (default): a flat ring that emits only from its front, with radiance `power_w / (π A)`.
    The camera sees it, and it shows in reflections; its back is black. Ring edges are
    256-segment polygons scaled so the ring's area is exact.
  - `direct_ring`: a narrow unbaffled LED emitter band of radial half-width `band_half_width_m`
    at the mid-radius, used for direct-glare comparisons.
  - `indirect_annular`: [calib-light](https://github.com/VitalyVorobyev/calib-light)'s 405 nm
    `bowl_with_side_wall` station — a concave diffuse PTFE reflector bowl (`bowl_rise_m`,
    `reflector_albedo`), a vertical outer side wall (`side_wall_height_m`), a matte-black inner
    baffle collar at `inner_radius_m` (`baffle_height_m`), and 16 recessed LED sectors weighted by
    optional `sector_weights` so neither the cameras nor a flat target see the emitters directly.
- **A target surface** is a glossy-diffuse material: the light and dark cells reflect diffusely
  with `white_reflectance` and `black_reflectance`. A `specular` front adds a Fresnel reflection
  of that refractive index, with a roughness matching `lobe_fwhm_rad`. Under a specular interface
  the diffuse part is the light that crosses it twice: at `n = 1.5` the cells look about 4 %
  darker than their reflectance.
- **A cover** is a glass slab of `thickness_m` and `refractive_index` over the whole pattern, in
  optical contact with it: light refracts at its top face, which is the only glass–air interface.
  A `clear` top is a mirror; an `anti_glare` one spreads the reflection into a lobe of
  `lobe_fwhm_rad`. A surface with its own `specular` front under a cover reflects at the
  glass–pattern interface. A cover needs a planar target. The slab spans the target's paper,
  which reaches at least three cover thicknesses past the pattern's ink (a frame of paper is
  added where it does not), so oblique rays under an edge marker do not leave through the slab's
  sides. A laser line on a covered target scatters on the pattern under a clear cover, and on
  the top face of an anti-glare one (below).
- **A polarising film** (`film` of an `area` or `annulus` light, or of a camera) passes light polarised
  along its axis, `axis_rad` from the light's x axis or from the image's rows. `transmittance` (0.8)
  is the share it passes along the axis, `extinction` (500) how many times less it passes across it.
  `power_w` stays the light's power without its film. A film on the light and another across it on
  the camera remove a clear cover's mirror image of the light and dim the print about six times:
  raise the exposure to match. Turning a film needs no new render. A print is taken to scramble
  polarisation completely. A light's film cannot be combined with an anti-glare cover, or with a
  glossy print that has no cover: the render says so. Against a renderer that traces polarised light, the
  level of each part of a test image agreed within 2 %, except on the cover's outline.
- **Paper and ink heights.** Measured ink (a ring grid's rings) lies exactly on the target's
  plane, where its ground-truth points are, and the paper under it lies 1 µm below. Either
  offset moves an edge seen at an angle: ink drawn 10 µm above its points, or paper 10 µm below
  the ink, shifted edges by a few hundredths of a pixel at 50°; paper 1 µm below, by about
  0.004 px. Disk marks that are not measured points (codes, orientation dots) are drawn 10 µm
  above the paper, as before.

When either is present, the render traces refractive caustics, keeps glossy reflections sharp,
follows up to 32 bounces, does not clamp bright paths and takes every sample asked for (no
adaptive sampling), so the radiance is unbiased and its noise falls with `--samples`.

A scene with an **enclosure** (a matte cell, [Scenes](scenes.md)) is rendered the same way, and
with more diffuse bounces: in a cell of wall reflectance ρ a path cut after N diffuse bounces
loses ρ^(N+1) of the walls' light (63 % at ρ = 0.95 with the usual 8), so the render follows the
N that leaves 1e-4: 15 at 0.56, 87 at 0.9, 179 at 0.95. Cycles stops at 1024, enough up to
ρ ≈ 0.99. The walls are thin and matte on both sides; they shade and are lit by everything. An
`area` light emits its `power_w` in radiant watts from its +Z side, as a Lambertian surface; a
camera does not see it directly, but a cover mirrors it.

Light that reaches a target after tens of bounces between white walls is sampled badly by a path
tracer: at 256 samples per pixel a white cell's own render noise was about 20 times a sensor's.
An enclosure is therefore rendered by **final gather** (`--enclosure-light final-gather`, the
default). For every pose, before its images, Blender bakes the radiance each wall sends back
into the cell on 15.6 mm texels: first with every bounce traced, then by one more bounce from
walls that emit the first map, which smooths its noise. The images are then rendered with the
inner faces of the walls emitting that map and reflecting nothing. Everything else in the cell keeps its
material, so the robot, the parts, the target and the cover's mirror image of the walls are
traced as before. In a furnished white cell the levels are within 0.8 % of a 16 384-sample
brute-force render, at 15 to 25 times less noise than brute force at the same samples; the gather
takes 10–17 s a pose, shared by every camera of the pose. `--enclosure-light path-traced`
renders the walls by brute force, as the reference. The numbers are in
`docs/measurements/g29_2_final_gather.md` in the repository.

A camera ray that meets a clear cover is both reflected (the cover's mirror image, its veil) and
refracted (the pattern under it), by Fresnel's reflectance `F`. A path tracer picks one of the
two at random, and in a white cell the veil is about half of the ink's level, so that draw was
a large part of the ink's render noise. Under a polished cover the render therefore takes both:
Blender renders a second view layer in which camera rays at the cover take only the mirror,
weighted by `F` (everything else is held out of it), the scene's own layer takes only the
refraction, weighted by `1 − F`, and the two are summed when the image is read. The levels are
unchanged. An anti-glare cover's rough top is still sampled whole.

Light that reaches a pattern under a cover has crossed the glass, and Cycles finds such paths only
when a sampled ray happens to hit the light. A covered target is therefore much noisier than a
bare one at the same samples. Over a 125–350 mm light table, 175 mm away, white paper at 1024
samples per pixel has 0.8 % relative noise bare and about 7 % under a 1.6 mm cover. Ring grids
are still found at 256 samples. The noise reaches a sensor's own shot noise (about 0.7 %) at
about 1 500 samples bare, but only at about 10⁵ covered. The smaller and farther the light, the
worse it gets. A uniform environment (`--ambient`) lights covered targets cleanly. The numbers
are in `docs/measurements/g24_3_cover.md` in the repository.

The light table and the cover were checked against their closed forms: the irradiance of the
ring on a plane within 0.08 % on and off its axis, the reflectance of a clear cover within
0.01 % of `F0`, and the image shift a 1.6 mm cover causes at up to 50° within 0.05 px of the
ground truth's prediction.

## Sensor model

`--sensor sensor.json` sets the sensor model directly, with the exposure folded into one number by
hand. It models a monochrome sensor the way the EMVA 1288 standard describes one: radiance →
photo-electrons (with pixel-to-pixel gain variation) → shot, dark and read noise → full-well
clipping → conversion gain and black level → quantisation. It adds no lens falloff.

| Field | Default | Meaning |
|---|---|---|
| `electrons_per_unit` | — | Photo-electrons per unit of linear scene radiance at the chosen exposure: exposure time × aperture × quantum efficiency, folded into one number. |
| `full_well_electrons` | — | Full-well capacity; brighter pixels clip. |
| `gain_dn_per_electron` | — | Conversion gain, digital numbers (DN) per electron. |
| `bits` | — | ADC bit depth, 1–16. Up to 8 bits gives an 8-bit PNG; deeper, a 16-bit PNG with the values left-aligned. |
| `read_noise_electrons` | 0 | Read noise (standard deviation). |
| `dark_electrons` | 0 | Mean dark signal per exposure. |
| `prnu` | 0 | Photo-response non-uniformity: the relative standard deviation of each pixel's gain. |
| `black_level_dn` | 0 | Offset added before quantisation. |
| `rgb_weights` | `[0.2126, 0.7152, 0.0722]` | The mono sensor's response to linear red, green and blue (Rec. 709 luminance by default). |
| `seed` | 0 | Seed of the fixed pixel-gain pattern. Temporal noise also mixes in the frame index, so renders are reproducible. |

Shot noise follows from the electron count. `examples/closed_loop_ur5e/sensor_linear.json` is a
linear 8-bit sensor whose electron counts are so high that it is effectively noise-free:

```json
{"electrons_per_unit": 1e9, "full_well_electrons": 2e9, "gain_dn_per_electron": 2.4e-7, "bits": 8}
```

### Choosing the values by hand

The photometric sensor above computes `electrons_per_unit` and the gain from the parts. To set
them by hand, start from the sensor's datasheet (the library's sensor items keep the full well, read noise and
quantum efficiency when known):

1. **`full_well_electrons`**, **`read_noise_electrons`** and **`bits`**: from the datasheet.
2. **`gain_dn_per_electron`**: to put the full well at the top of the ADC range, take
   `(2^bits − 1) / full_well_electrons`. A higher gain clips before the full well, as a camera's
   analogue gain does.
3. **`electrons_per_unit`** sets the exposure. With `--ambient 1` and no other
   lights, a light target square (albedo 0.85) that sees the whole environment renders at a
   linear value of about 0.85. To put it at a fraction `f` of the full well, take
   `electrons_per_unit ≈ f × full_well_electrons / 0.85`. Around `f = 0.7` leaves headroom for
   brighter spots; a lower `f` gives darker, noisier images.
4. **`prnu`**, **`dark_electrons`** and **`black_level_dn`**: from the datasheet if you have
   them; a PRNU of about 0.01 (1 %) is typical.

For a sensor like the Sony IMX174 (32 000 e⁻ full well, 6 e⁻ read noise, 12-bit):

```json
{
  "electrons_per_unit": 26000,
  "full_well_electrons": 32000,
  "gain_dn_per_electron": 0.128,
  "bits": 12,
  "read_noise_electrons": 6,
  "prnu": 0.01,
  "seed": 1
}
```

The light squares then collect about 22 000 electrons, a shot-noise signal-to-noise ratio of about
150. The datasheet values in the examples' library are illustrative: check them before relying on
the noise level.

## The Blender version

Renders are validated with the Blender version pinned in `etendue.toml` (5.2: a pin `X.Y` accepts
every `X.Y.Z`, a pin `X.Y.Z` only that version). etendue reads the nearest `etendue.toml` with a
pin above the scene, then above the working directory, and refuses another version unless
`--allow-blender-version` is given; with no pin found it renders and warns. See
[Troubleshooting](troubleshooting.md#blender).

## Laser images

A camera that images a laser also gets `images/<camera>/<capture>_laser.png`. In a rig with one
laser per camera, each camera images its own laser; a laser that names no camera is imaged by
every camera. The board image stays free of the laser.

Laser images are sequential exposures, one camera and its own laser at a time: no camera's laser
image holds another camera's laser.

The laser image is the same capture with the scene's light dimmed to `--laser-ambient` (default
0.1), plus the stripe. A photometric document with a `laser_frame` gives laser images their own
exposure instead, and leaves the scene's light as it is:

```json
"laser_frame": { "exposure_s": 0.00009, "gain": 4 }
```

`gain` multiplies the conversion gain (DN per electron) of the scene images, so the top code is
reached at `1/gain` of the well; 1 by default. A light table left on during a 90 µs laser frame
then reads `(90 µs × 4) / (20 ms × 1) = 1.8 %` of its level in a 20 ms target frame. The stripe is not path-traced: etendue composites it from the render's
depth, normal and albedo:
- Lambertian reflection of a line laser whose power (`power_w`, default 0.5 mW) is spread evenly
  over the fan;
- a Gaussian beam profile across the fan, as wide as the beam is where it hits;
- shadows, from depth views rendered at the laser.

**On a covered target** the cover says where the line scatters (`laser_scatter` of the
surface's `cover`; left out, the finish decides):

- **`pattern`**, the default of a `clear` cover (an e-paper reader's front glass). The laser's
  rays refract entering the cover and scatter on the pattern under it, and each camera sees the
  line through the glass, refracted again, as it sees the pattern's own features. The ground
  truth's stripe points are on the pattern (`z = 0`), and their pixels are where each point's
  ray leaves the cover. A fan is not a plane inside the glass (a ray along the line refracts
  more steeply than one across it), so the rays start at the laser's apex. In the render the
  line's brightness follows the pattern under it: the compositor refracts each pixel's ray to
  the pattern, reads ink or paper there, and lights it with the beam's irradiance where that
  light entered the cover, less the Fresnel loss on the way in and out and the factor `1/n²` of
  radiance leaving glass. The top face adds its own reflection at the unrefracted position: the
  GGX lobe of an `anti_glare` finish, and nothing for a polished `clear` one away from the
  mirror direction (the surface model has no residual scatter of polished glass, so the faint
  top-face return real covers show is not drawn).
- **`cover_top`**, the default of an `anti_glare` cover (a matte top). The ground truth cuts the
  stripe on the plane the cover's thickness above the pattern, and the cameras see it there
  without refraction. The glass has no diffuse colour, so the compositor gives its top face
  one: the cover's Fresnel reflectance at normal incidence, `((n − 1)/(n + 1))²` (0.04 at
  `n = 1.5`), treated as Lambertian. That sets the stripe's brightness against the dimmed
  scene, not its position or width.

Not drawn in either: the light the top face sends back down inside the glass, which lands
millimetres from the line as a faint halo, and the beam's mirror image in the cover.

The two differ by a fraction of the cover's thickness on the target, a pixel or more: under a
1.55 mm cover, a calibration that reads a pattern-scattered line on the top face puts the laser
plane about 0.1 to 0.25 mm short of the light, seen from the camera. `etendue calibrate` tells
calibration-rs (1.5.0 and later) where the dataset's line scatters, with each laser's apex for a
line on the pattern, so its planes close on the truth either way
([`--cover-model`](cli.md#calibrate)).

The power is as the camera responds to it: it counts the same in every colour channel. The stripe
is as sharp as the pinhole render (no defocus) and has no speckle.

**References:** [Blender Cycles](references.md#cycles); [Walter et al. 2007](references.md#walter2007); [Saunderson 1942](references.md#saunderson1942); [Goral et al. 1984](references.md#goral1984); [EMVA 1288](references.md#emva1288).
