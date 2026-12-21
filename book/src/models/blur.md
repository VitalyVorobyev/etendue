# Defocus and the blur budget

A corner detector needs a sharp corner, and a laser-line extractor a narrow, well-shaped stripe.
Both degrade as the image blurs. In a calibration cell the blur is set by geometry: a camera is
sharp only around its focus distance, and the board or the part moves through a range of depths.
etendue keeps a **blur budget**: the total blur, in pixels, that a point may have and still count
as seen. It combines two physical sources, defocus and diffraction, and it decides where a head
is usable, what a rig covers and what the optimiser aims for.

## Geometric defocus: the circle of confusion

A point off the plane of best focus forms its sharp image in front of or behind the sensor. The
cone of light from the exit pupil to that image point is cut by the sensor in a disc, the
**circle of confusion** (CoC).

<svg viewBox="0 0 600 180" role="img" aria-label="Circle of confusion from the exit pupil cone" style="max-width:600px;width:100%;color:currentColor">
  <g stroke="currentColor" fill="none" stroke-width="1.5">
    <line x1="20" y1="90" x2="585" y2="90" stroke-dasharray="4 3"/>
    <line x1="470" y1="40" x2="470" y2="140" stroke-width="2"/>
    <line x1="150" y1="30" x2="150" y2="150" stroke-width="3"/>
    <path d="M150 30 L420 90 L150 150"/>
    <path d="M420 90 L470 101 M420 90 L470 79" stroke-dasharray="3 2"/>
    <line x1="490" y1="79" x2="490" y2="101"/>
    <path d="M150 165 L420 165 M150 160 L150 170 M420 160 L420 170"/>
    <path d="M420 120 L470 120 M420 115 L420 125 M470 115 L470 125"/>
  </g>
  <circle cx="420" cy="90" r="3" fill="currentColor"/>
  <g fill="currentColor" font-family="sans-serif" font-size="13">
    <text x="105" y="25">exit pupil, ⌀ Dₓ</text>
    <text x="395" y="80">image</text>
    <text x="478" y="35">sensor</text>
    <text x="497" y="95">c</text>
    <text x="275" y="160">ℓ</text>
    <text x="440" y="137">δ</text>
  </g>
</svg>

By similar triangles,

$$
c = D_x\,\frac{\delta}{\ell}, \qquad D_x = m_p\,\frac{f}{N},
$$

where $D_x$ is the exit pupil's diameter, $\ell$ the distance from the exit pupil to the image
point, and $\delta$ the distance between the image point and the sensor. The image point comes
from the Gaussian lens equation: an object at distance $d_P$ from H images at
$s = f d_P / (d_P - f)$ behind H′. For a thin lens with its pupil on it ($m_p = 1$, the exit
pupil at H′) this is the textbook

$$
c = \frac{f}{N}\,\frac{|s - v_0|}{s} .
$$

The CoC in pixels is $c / p$, with $p$ the pixel pitch. With an untilted sensor, $c$ depends only
on the point's depth, not on where it is in the field; an ideal lens has no other off-axis blur.

With a [tilted sensor](../scheimpflug.md) the sensor cuts the cone obliquely, and the blur is no
longer a disc: it is the exit pupil projected from the image point onto the tilted plane, with
a density that is not quite uniform and a centre slightly off the chief ray. etendue computes the
**second moments** of that footprint (its covariance and centroid, in closed form, exact for an
ideal lens whose entrance pupil is uniformly filled) and reports the CoC as the diameter of the
uniform disc with the same second moment, $c = 4\sigma$.
Without tilt this is the disc above; with tilt it depends on the field position as well as the
depth. The centroid's offset from the chief ray is small (a fraction $\tan\tau/(4N_w)$ of σ, of
opposite sign on the two sides of the plane of best focus), so the blur's centre is, for
practical purposes, the projection.

**How the pupil is filled.** A uniformly filled pupil is the far-field limit. A point at distance
$L$ from the entrance pupil (radius $\rho_E = f/2N$) sends each element of the pupil the flux of
its solid angle, $\cos\theta_p / r^2$, which is larger on the side of the pupil nearer the point;
a Lambertian surface adds its emission angle, $\cos\theta_s$. Across the pupil the weight
varies about linearly, which moves the blur's centroid toward the point's side by about

$$
\frac{\Delta}{\sigma} \approx \frac{3}{2}\,\frac{\rho_E \sin\theta}{L}
  = \frac{3}{4}\,\frac{(f/N)\,\sin\theta}{L}
$$

for a point source at field angle θ ($\approx (f/N)\sin\theta / L$ for a Lambertian surface
facing the lens), and changes σ only at second order. For a small-aperture close-range camera
(16 mm at f/8, θ = 0.3 rad, $L$ = 300 mm) that is $1.5\cdot10^{-3}\,\sigma$: a thousandth of a
pixel on a 1 px blur. It matters only for a wide aperture close to the lens on a large blur:
8 mm at f/2, 0.35 rad off axis at 75 mm, moves a 20 px blur's centre by about 0.3 px.
`defocus_footprint` takes the weighting (`PupilWeighting`: uniform, a point source, or a
Lambertian surface with its normal); with a point source or a surface its moments are a quadrature
exact to rounding, and gate G25.1 checks all three against a ray trace whose rays carry their
flux.

**Worked example.** 25 mm at f/4 on 5.86 µm pixels, focused at 0.5 m (from the image plane), on
the axis:

| Depth | 450 mm | 480 mm | 500 mm | 520 mm | 550 mm | 600 mm |
|---|---|---|---|---|---|---|
| CoC | 7.02 px | 2.62 px | 0 | 2.41 px | 5.68 px | 10.36 px |

The blur grows faster on the near side than on the far side, so the in-focus range is not
centred on the focus distance.

## Diffraction: the Airy disc

Even a perfectly focused point is blurred by diffraction at the aperture. etendue takes the
diameter of the Airy disc to its first dark ring,

$$
a = 2.44\,\lambda\,N_w, \qquad N_w = N\left(1 + \frac{m_0}{m_p}\right),
$$

with $N_w$ the working f-number (see [Physical cameras](../physical_cameras.md)) and $\lambda$
the wavelength: the laser's for a triangulation head, 550 nm for a camera without a laser of its
own. For the example, $N_w = 4.22$ and the Airy disc is 1.16 px at 660 nm, 0.97 px at 550 nm.
As a Gaussian (below) it is much narrower than its first dark ring: $\sigma_{\text{airy}} =
0.42\,\lambda\,N_w$, 0.20 px at 660 nm and 0.17 px at 550 nm.
It grows in proportion to the f-number: stopping down from f/4 to f/16 shrinks defocus by four
and grows diffraction by four. That trade is what the [head optimiser](heads.md) balances.

## The total

The two sources are combined as independent blurs, by root sum of squares:

$$
b = \sqrt{c^2 + a^2} .
$$

This is the **total blur** the Optics and Rigs workspaces show, map and limit (`blur_px` in the
kernel's output; `coc_px` and `airy_px` are its parts). A point counts as sharp when $b$ is at
most the **max blur** you set (2 px by default).

## Depth of field

Along the axis, the blur reaches a limit $c_{\max}$ at two depths. Solving $c = c_{\max}$ for
the image distance $s$ gives, with $s_{E'}$ the exit pupil's distance behind H′,

$$
s_{\text{near}} = \frac{D_x v_0 - c_{\max}\,s_{E'}}{D_x - c_{\max}}, \qquad
s_{\text{far}} = \frac{D_x v_0 + c_{\max}\,s_{E'}}{D_x + c_{\max}},
$$

and each image distance maps back to an object depth by the lens equation. When $s_{\text{far}}$
reaches the focal length the far limit is at infinity: the focus distance where that happens is
the **hyperfocal distance**.

For the example (depths from the image plane):

| Limit | Near | Far | Hyperfocal |
|---|---|---|---|
| 1 px | 492.2 mm | 508.1 mm | 26.7 m |
| 2 px | 484.6 mm | 516.5 mm | 13.4 m |

A rig judges sharpness with the total blur, so its sharp range along each camera's axis is the
depth of field for the CoC that leaves room for diffraction, $c_{\max} = \sqrt{b_{\max}^2 - a^2}$.
When diffraction alone exceeds the limit, the camera is sharp nowhere. The studio's default
stereo pair (IMX174 with a 25 mm lens at f/4, refocused on 400 mm, a 2 px limit) is sharp from
391 to 409 mm along each axis.

Try it: move the f-number and the focus, and watch the defocus curve narrow while the Airy floor
rises. The depth of field is where the total stays under the limit.

<div class="etendue-demo" data-demo="blur"></div>

## Blur in the detectors' vocabulary

etendue's design tools speak in diameters: the CoC, the Airy disc to its first zero, and their
root sum of squares as the total blur a head or a rig limits. A detector speaks in Gaussians.
calibration-rs's detectors report each feature's blur as the covariance $\Sigma$ (px²) of the
Gaussian PSF that best explains it, **including the pixel's own area**, and its size as
$\sigma = \sqrt{\operatorname{tr}\Sigma / 2}$. etendue predicts the same quantity:

$$
\Sigma_{\text{det}} = k_d^2\,\Sigma_{\text{defocus}}
  + \left(\sigma_{\text{airy}}^2 + \sigma_{\text{floor}}^2 + \tfrac{1}{12}\right) I .
$$

- $\Sigma_{\text{defocus}}$ is the defocus footprint's second moment. A uniform disc of diameter
  $c$ has $\sigma = c/4$: the CoC is $4\sigma$.
- $\sigma_{\text{airy}} = 0.42\,\lambda N_w$ is the Gaussian that best fits the Airy pattern
  (least squares, peaks matched). The Airy pattern's own second moment is infinite (its rings
  fall off too slowly), so a fit is the only Gaussian equivalent.
- $\sigma_{\text{floor}}$ is a per-camera floor that ideal optics leave out: lens aberrations, the
  target's print or display. It is measured on a camera's real images, not predicted, and is 0
  by default.
- $1/12$ px² is the pixel: a square pixel integrates over a unit box.
- $k_d$ is the **detector constant**, the ratio of the σ a detector reads to the footprint's
  second-moment σ. A defocus disc has sharp edges, and a Gaussian fitted to its edge is wider
  than its second moment: about $0.27\,c$ against $0.25\,c$. The ratio depends on the target and
  the detector, so etendue takes it as an input (1 by default) to be calibrated per target kind.

This is a model of what a Gaussian-fitting detector reads, not a theorem. The PSF is the
convolution of its parts, and second moments add under convolution where they exist: the defocus
footprint's and the pixel's enter exactly. The Airy pattern has none and enters as its fitted
σ; the floor is measured as a detector reads it. $k_d$ scales the defocus term only, because it
is the one term not already in the detector's terms; and where the terms are comparable, the sum
of variances of a disc and a Gaussian is itself an approximation for a Gaussian fit, which $k_d$,
calibrated per target kind on that mix, absorbs.

**Worked example.** For the 25 mm lens at f/4 at 480 mm (CoC 2.62 px, 550 nm): $\sigma_{\text{defocus}}
= 0.655$ px, $\sigma_{\text{airy}} = 0.17$ px, the pixel 0.29 px, so $\sigma = 0.73$ px with no
floor. Matching a Gaussian's half width to the total diameter, as earlier versions of this page
did ($\sigma = b/2.355$ with $b = 2.79$ px), gives 1.19 px: about 60 % too wide. A 2 px diameter
budget is a defocus σ of 0.5 px, not 0.85.

## The plane of best focus and pupil magnification

The plane of best focus is the conjugate of the sensor plane (the
[Scheimpflug](../scheimpflug.md) and hinge rules); it depends on the lens's conjugates and the
sensor's **physical** tilt, not on the pupils. A calibration does not see the physical tilt. It
sees the model tilt $\tau'$ of calibration-rs's tilted-sensor model, and for a tilt about one axis

$$
\tan\tau' = \frac{\tan\tau}{m_p} ,
$$

with $m_p$ the pupil magnification ([Physical cameras](../physical_cameras.md)). Real lenses
often have $m_p$ well above 1 (2.2–3.0 on the machine-vision lenses etendue has been compared
with), so a calibrated tilt is a physical tilt several times larger, and the plane of best focus
tilts much further. An 8 mm lens focused at 150 mm with a calibrated tilt of 5° about x: with
$m_p = 1$ the plane of best focus is tilted 55.6° from fronto-parallel; with $m_p = 2.3$ the
physical tilt is 11.4° and the plane is tilted 73.4°. Taking $m_p = 1$ for such a camera puts the
sharp band 18° away from where its images are sharp.

`physical_tilt_from_model` converts. About one axis it is the formula above, exactly. About both
axes with $m_p \ne 1$ the camera has a small skew that calibration-rs's model (and any skew-free
model) cannot hold, so no calibrated tilt is exact; the conversion matches the part of the
projection a calibration fixes the tilt by, and the skew left over is at most 1.3 % of the focal
length for tilts up to 15° and a second axis up to 1° (with $m_p$ = 0.5; 0.4 % with
$m_p$ = 2.3).

A real camera's $m_p$, focus and detector ratio can be fitted from its own calibration run:
[`etendue real blur`](../cli.md#real-blur) fits them to the blur the detectors measured at every
feature. On real tilted cameras the calibrated tilt's direction also needed a turn of a few
degrees about the axis (one more parameter, `tilt_azimuth_deg`) for the plane of best focus to
lie where the blur puts it (the same turn on two datasets of the same rig). Why the calibrated
direction is off is not settled; a calibration fixes the tilt by the projection alone.

## Assumptions and limits

- **Ideal lens.** No aberrations: spherical aberration, coma, astigmatism and field curvature
  would add blur that varies across the field. Real lenses are rarely diffraction-limited at
  wide apertures, so treat a predicted blur below about 1 px with suspicion.
- **Diameters in the design tools.** The head's and rig's total blur adds the CoC and the Airy
  diameter to its first zero by root sum of squares, the classical spot-diameter rule, a design
  criterion rather than a PSF. The detectors' vocabulary above is a model of a Gaussian fit (see
  there), and includes the pixel.
- **The defocus footprint is exact for an ideal lens in geometric optics**, for any sensor tilt
  and pupil magnification, with the pupil filled as named (uniformly, by a point source or by a
  Lambertian surface): against a brute-force ray trace through the pupils, its σ and centroid
  agree to rounding (gate G25.1). An unvignetted pupil is assumed; the CoC is the uniformly
  filled pupil's.
- **Depth of field is along the axis, without tilt.** With a sensor tilted by θ the blur on the
  axis is larger by about $\theta^2/4$ (1.7 % at 15°).
- **Blur in synthetic images.** Renders use pinhole cameras; a photometric render with a `blur`
  section (and a replay with one in its cell) blurs each image with this page's model afterwards,
  pixel by pixel: see [Blur in the images](#blur-in-the-images) below and
  [Synthetic images](synthetic_images.md#blur).

## Blur in the images

A render is a pinhole's: every point of the scene is imaged sharp. etendue blurs it afterwards,
with a point spread function (PSF) that varies from pixel to pixel, in linear radiance, on the
image remapped onto the calibrated camera and before the sensor model (so the noise is not
blurred).

**The PSF of a pixel.** The pixel's chief ray meets the scene at a point; the PSF is that
point's defocus footprint (above, with its covariance and its centroid offset from the chief
ray), convolved with a Gaussian of $\sigma = \sqrt{\sigma_{\text{airy}}^2 + \sigma_{\text{floor}}^2}$.
The footprint's shape is not a Gaussian: it is the exit pupil projected onto the sensor, a
uniform disc on an untilted sensor and the projective image of one on a tilted sensor. The
operator draws that shape: from the footprint's covariance and centroid it recovers the
projective disc with those moments (`B u / (1 − γ·u)` for `u` in the unit disc), then corrects it
by an affine map so its first two moments are exact. A Gaussian of the same σ would round every
edge off differently: a disc's edge spread is steeper. The centroid moves for two reasons, drawn
differently: perspective (a tilted sensor pushes the footprint's edge to one side) shapes the
disc, and the pupil's uneven fill (a Lambertian target is brighter through one side of the pupil)
is a density ramp across an unmoved disc. On an untilted sensor the offset is all fill; drawn as
perspective, it moved ring centres by 0.006 px at σ 4 px.

**Which point, at which depth.**
- **The target**, where the pixel's ray meets a flat target (a printed board or ring grid, within
  its print) and the render's depth pass sees nothing more than 5 mm and 1 % in front of it: the
  point is on the target's plane, exactly, and the pupil is filled as a Lambertian surface fills
  it.
- **Everything else** (the robot, the table, the light table seen directly): the render's depth
  pass, the point at that depth along the pixel's ray (nearest canonical pixel, never interpolated
  across an edge), the pupil filled uniformly.
- **Nothing** (the world background): sharp.

So a mirror image in a cover over the target, and anything seen through the cover's glass, is
blurred as the target's surface is, not as the mirrored or refracted object would be. A laser
image is blurred with the same field.

**Discretisation.** The operator scatters every source pixel's light through its kernel, so each
pixel's light lands where its own PSF puts it (a gather would use the receiving pixel's PSF).
- The disc is sampled by a polar product rule, Gauss–Legendre in $r^2$ and the trapezoid rule in
  angle, about one node per pixel of its radius (`DEFAULT_NODE_SPACING_PX`); the rule is exact
  for the disc's first two moments.
- Each node is spread over the pixels by the Keys cubic (a = −½), which reproduces quadratics: the
  discrete kernel's weight, centroid and covariance are exact wherever its centre falls between
  pixels. No pixel locking, and no extra $1/12$.
- The Gaussian part is separable, taps $(g * \varphi)(n)$ to ±6σ.
- On a supersampled render the scatter runs at the render's sub-pixels: each source at the
  coarsest level of the supersampling where its total σ spans at least 4 sub-pixels, and the
  levels are summed after boxing down. A small blur is drawn finely; a large one cheaply. Each
  sub-pixel takes its pixel's PSF (the nearest, never interpolated across a depth edge).
- **The frame's edges.** Light reaches the frame from beyond it. The render covers a margin
  around the frame (`margin_px`), the field is computed over it, and the frame is cut out after
  the blur. A stated margin binds: a blur that would reach past it is refused. Without one, the
  render takes 32 px, or the farthest the blur could reach at any of its views (the targets'
  planes, and anything else at infinity) when that is more. Without a margin
  (`apply_supersampled`) the scene is continued beyond the frame by its edge pixels, which is
  exact only for a scene uniform across its edge.

Measured against the exact image (gate G25.2: every pupil sample a homography, the target
planar, sensors tilted up to 15°), the error is 0.31 % of the contrast at most over σ 0.5–4 px
and the whole frame (0.027 % RMS) at 4× supersampling (the replay's default), 1.1 % at 2× and 6 % at
pixel rate; the image is not shifted (≤ 0.001 px). What calibration-rs's detectors make of the two
images agrees within 0.005 px in most cases but not all: at 4×, chessboard corners up to 0.027 px
apart at σ 4 px and on a 15° sensor, coded rings up to 0.016 px, and detection sets that differ by
features the detector finds at only some dither offsets; noise of the images' RMS difference alone
moves the same detectors' centres by up to 0.02 px. Over the features the detector finds stably,
the two images' centres differ by a common shift of at most 0.004 px plus an affine residual of at
most 0.007 px RMS, the sets are identical and the detector's σ agrees within 3.6 % (median), which
is what the gate, as restated, asks at 4×. The detector's σ is not a constant multiple of
the model's: 1.05–1.37 times it, depending on σ and the target (G25.3). The measurements are in
`docs/measurements/g25_2_blur_operator.md` in the repository.

**The pixel's area.** The detector's $1/12$ px² is the pixel's own area, which the render
supplies: the box remap of a render at supersampling $s$ integrates the scene with a variance of
$1/12 + 1/(6s^2)$ px², the second term the bilinear reads (measured over the sampling phase; a
test checks it to $2\cdot10^{-4}$), plus Cycles' pixel filter, about $0.043/s^2$. The blur adds
no $1/12$ of its own. At the replay's $s = 2$ the render's own blur is about 0.05 px² beyond the
pixel: a 1 px σ reads about 2 % wider.

**Ground truth stays the chief ray.** The blur moves a feature's centre by the footprint's
centroid offset, and the detector may move it further on an asymmetric PSF. That shift is part of
what the images show, never folded into `gt.json`: it is measured as the detector's bias.

API: `etendue-synth::blur` (feature `images`): `BlurCamera` (the field of a camera from its
optics and calibrated model), `PsfField` (a per-pixel covariance and centroid, with the fill's
part of the centroid if known, which another simulator can fill with its own), `BlurCamera::with_margin`,
`BlurOperator::apply` / `apply_supersampled` / `apply_with_margin`, `remap_subpixels`,
`remap_depth`; `blur::reference::Planar` (feature `blur-reference`: the exact image of a planar
target, for tests and gates).

API: `etendue-optics` (re-exported by `etendue-core::optics`) `CameraOptics::coc_px`,
`airy_diameter_m`, `depth_of_field`, `defocus_footprint` (with a `PupilWeighting`),
`plane_of_best_focus`, `blur_budget`, `physical_tilt_from_model`;
`etendue-core` `rig::sharpness`.

**References:** [Bell, Xu and Zhang 2016](../references.md#bell2016); [Cai et al. 2017](../references.md#cai2017); [Schmalenberg and Zelek 2024](../references.md#schmalenberg2024); [Mallon and Whelan 2007](../references.md#mallon2007); [Heikkilä 2000](../references.md#heikkila2000); [Ahn, Warnecke and Kotowski 1999](../references.md#ahn1999).
