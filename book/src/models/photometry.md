# The camera equation

A render is the radiance of the scene. A sensor counts electrons. Between the two are the lens's
aperture and transmission, the falloff across the field, the pixel's area, the quantum
efficiency and the exposure. `etendue render --photometric` computes each of them from the
camera's physical optics ([Physical cameras and the thick lens](../physical_cameras.md)) and a
library sensor part, instead of folding them into one hand-set number
([Rendering](../rendering.md#photometric-sensor)).

Units are SI: radiance $L$ in W/(m²·sr), irradiance in W/m², lengths in metres, time in seconds.

## Irradiance on the sensor

The lens conserves radiance along a ray, apart from its transmission $T$. Seen from a point $p$
on the sensor, the exit pupil therefore shows the radiance $T L$ of the scene along that pixel's
chief ray. With a pupil small against its distance, the irradiance at $p$ is that radiance times
the pupil's solid angle, oblique twice:

$$
E(p) = T\,L\;\frac{\pi D'^2}{4}\,\frac{\cos\theta_p}{\rho^2}\;\cos\theta_s ,
$$

- $D' = m_p f/N$ is the exit pupil's diameter ($m_p$ the pupil magnification);
- $\rho$ is the distance from $p$ to the exit pupil's centre E′;
- $\theta_p$ is the chief ray's angle to the lens axis, which is the pupil's normal: the
  **obliquity at the pupil**;
- $\theta_s$ is its angle to the sensor's normal: the **obliquity at the sensor**. A Scheimpflug
  sensor is tilted, so $\theta_s \ne \theta_p$.

$p$ is where the pixel physically is: `pitch` per pixel along the sensor's axes from the principal
point. Distortion bends the rays that reach a pixel but does not move it, so it does not enter.

**On the axis**, at the principal point, $\rho$ is the distance from E′ to the sensor and
$\cos\theta_p = 1$. Untilted, this is the paraxial camera equation with the working f-number at
the focus setting:

$$
E_0 = T\,L\,\frac{\pi}{4N_w^2}, \qquad N_w = N\left(1 + \frac{m}{m_p}\right),
$$

with $m$ the magnification at the focus distance; for a thin lens ($m_p = 1$),
$N_w = N(1+m)$. A tilted sensor multiplies it by $\cos\tau$, the angle of its normal to the axis.

## Electrons

A pixel of pitch $a$ receives $\Phi = E\,a^2$. Over an exposure $t$, at the wavelength
$\lambda$ (one wavelength: the model is monochromatic), it collects

$$
e = \eta(\lambda)\,\frac{\Phi\,t}{h c/\lambda} + i_d\,t
  = L \cdot \mathrm{RI}(p) \cdot r \cdot t + i_d\,t ,
$$

where $\eta$ is the quantum efficiency (the part's `qe_curve` interpolated linearly, or its
`peak_qe`), $i_d$ the dark current, and $r$ the **rate on the axis**: electrons per second per
unit radiance at the principal point. The noise chain that follows (shot, read, PRNU, full well,
gain, quantisation) is the sensor model's ([Synthetic images](synthetic_images.md)); its
`electrons_per_unit` becomes $r\,t$ and its dark electrons $i_d\,t$.

On the axis, this counts the same electrons as the stripe radiometry
([Stripe radiometry and SNR](radiometry.md)) for a Lambertian patch of the same radiance: that
chain counts in object space (the pixel's footprint under the entrance pupil's solid angle) and
the distance cancels. The two agree to $10^{-12}$ for untilted sensors. For a tilted sensor the
stripe chain takes a pixel's footprint from $f_x$ alone and leaves out the $\cos\tau$ above.

## Relative illumination

The **relative illumination** $\mathrm{RI}(p) = E(p)/E_0$ is the falloff across the field.

- **Untilted**, $\theta_s = \theta_p = \theta'$ and $\rho = \rho_0/\cos\theta'$, so it is the
  $\cos^4$ law in the image-side angle $\theta'$: $\tan\theta' = \tan\theta/m_p$, with $\theta$ the
  field angle in object space. A thin lens falls off as $\cos^4\theta$. A retrofocus lens
  ($m_p > 1$, the exit pupil far from the sensor) falls off less, which is why such designs are
  used.
- **Tilted**, the pupil and the sensor obliquities differ, and $\rho$ follows the tilted sensor.
  On the side of the sensor nearer the lens, close to the axis, the ratio can exceed 1 slightly
  (at most 1.003 for the IMX174 + LM25HC at f/4 with the laser Scheimpflug example's tilt,
  `[0.05, −0.01]` rad, whose corners fall to 0.86–0.91).

With $m_p = 1$, the falloff equals each pixel's étendue in object space, computed independently
from the camera model's back-projection; the tests check it to $10^{-12}$, tilted and untilted.

The falloff is applied to the remapped image, at the real camera's pixels, before the sensor.

## Exposure

One exposure serves a camera for the whole run, as in a real fixed-exposure capture. It is
either fixed, or **automatic**: the exposure at which the 99.9th percentile of the camera's
pixels (radiance times falloff, over every image of the run) collects `fill` of the full well
(0.7 by default). A high percentile rather than the maximum keeps a specular glint from setting
the exposure. It is clamped to `[min_s, max_s]`; the report says when it was.

## A cover over the light table

A target under a glass or plastic cover, lit by a light table, looks different from the bare
target in two ways that matter for calibration: the print is darker, and the cover mirrors the
table.

### The print is darker

The pattern sits in optical contact with the cover, so the light it scatters is inside the glass.
Only the light within the critical angle, $\theta_c = \arcsin(1/n)$, leaves through the top face;
the rest is reflected back onto the print, which absorbs part of it and scatters the rest again.
The radiance that leaves is the radiance in the glass divided by $n^2$. For a print of
reflectance $\rho$, lit through the top face's transmittance $T$, the radiance seen through the
cover against the bare print's is about

$$
\frac{L_\text{covered}}{L_\text{bare}} \approx \frac{T_\text{in}\,T_\text{out}\,/\,n^2}{1 - \rho\,\left(1 - \bar T/n^2\right)},
$$

with $\bar T$ the top face's transmittance averaged over the hemisphere. A white print
($\rho \to 1$) loses little; a dark one loses most of $1/n^2$. This is why wet surfaces look
darker. For an E-Ink display's white state (0.20) under glass of $n = 1.5$ it is about 0.45 at
the light table's angles: the paper is less than half as bright as without the cover (the
renderer gives 0.46 over the light table, against the display's own glossy front). The
automatic exposure makes up much of the level, but it is set by the brightest pixels, and under
a cover those are the table's mirror image: over the recommended table the exposure grows by
about 1.5 times, not 2.2, and the paper ends about a sixth darker in the image.

### The cover mirrors the table

The cover's top face reflects about 4 % of the light that falls on it ($F_0 = ((n-1)/(n+1))^2$
for $n = 1.5$, more at grazing angles). The camera sees, superimposed on the print, a mirror
image of whatever lies in the specular direction. Over a light table, that is the table:
a bright annulus with the dark hole in it. On a clear cover the image is sharp; an anti-glare
finish spreads it by its lobe. Under the bright part the print's contrast falls: the reflected
light adds the same amount to paper and ink.

**Where it falls.** Take the target's plane $\Pi$, the camera's entrance pupil $E$ and a point $Q$
on the table. The camera sees $Q$ mirrored at the point $S$ of $\Pi$ where the line from $E$ to
$Q$'s mirror image crosses the plane. With $d_E$ and $d_Q$ the distances of $E$ and $Q$ from
$\Pi$, and $X_\perp$ the foot of a point $X$ on $\Pi$,

$$
S = \frac{d_Q\,E_\perp + d_E\,Q_\perp}{d_E + d_Q} .
$$

$S$ lies between the two feet, nearer the one of the point closer to the plane.

- **A level target, the camera at the table's plane** ($d_E = d_Q = h$): $S$ is the midpoint of
  $E_\perp$ and $Q_\perp$. The table's annulus of radii $r_\text{in}$ to $r_\text{out}$ appears
  on the target as an annulus of radii $r_\text{in}/2$ to $r_\text{out}/2$, centred halfway
  between the point above the camera and the point above the table's centre, **whatever the
  height** $h$. The hole's image is a dark disc of radius $r_\text{in}/2$; the target beyond it,
  out to $r_\text{out}/2$, shows the table.
- **A target tilted by $\tau$**, its centre at height $h$ above a camera on the table's axis:
  in the target's plane, with $u$ along the tilt from the target's centre and $v$ across it, the
  table's point $(x, y)$ appears at

  $$
  u = h\sin\tau + \frac{h\cos^2\tau\;x}{2h\cos\tau - x\sin\tau}, \qquad
  v = \frac{h\cos\tau\;y}{2h\cos\tau - x\sin\tau} .
  $$

  The hole's image moves by $h\sin\tau$ towards the camera's side and is stretched on the side
  the target leans down to.
- **The camera below the table's plane** by $e$, the target level: the table's radius $\rho$
  appears at $\rho\,(h + e)/(2h + e)$, between $\rho/2$ and $\rho$.

**Reading it.** To keep the table's mirror image off the target, the hole's image must cover the
target: about $r_\text{in} \ge 2\,(a + c/2)$ for a target reaching $a$ from its centre and a
camera $c$ off the table's axis (level target, cameras at the table's plane). A smaller outer
radius shrinks the bright annulus to $r_\text{out}/2$; a target larger than that shows the dark
again beyond it. An anti-glare finish of lobe width $\alpha$ blurs the image's edges by about
$\alpha\,d_E d_Q/(d_E + d_Q)$, $\alpha h/2$ for a level target.

**Soft edges.** A table that ends at an edge shows that edge in the cover, a step of brightness
across the print. An annulus with an `edge_taper` has none: over a width $w$ from each edge its
radiance rises from zero as a raised cosine, $L\,(1 - \cos(\pi d/w))/2$ at the distance $d$ from
the edge. Its `power_w` is still everything it emits, so its radiance is that of a uniform ring of
the area

$$
A_\text{eff} = \pi\,(r_\text{out}^2 - r_\text{in}^2)
  - \pi\,w_\text{in}\,(r_\text{in} + k\,w_\text{in})
  - \pi\,w_\text{out}\,(r_\text{out} - k\,w_\text{out}), \qquad k = \tfrac12 - \tfrac{2}{\pi^2},
$$

and its irradiance on a parallel surface is the uniform disc's, averaged over each ramp. The
mirror image keeps the geometry above; its borders become ramps of the same relative width.

The cover study in the repository's measurement records (`g24_5_cover_study.md`) measures what
this does to detection and calibration over the recommended table.

### Checking a cell: the mirror footprint

The formulas above describe one view. To check a whole program (every camera at every capture)
etendue has a fast geometric test, `etendue glare` on the command line and **Reflections** on the
Simulate workspace's camera wall.

![The mirror footprint](mirror_footprint.svg)

Mirror the camera's entrance pupil $C$ in the target's plane $\Pi$ to get $C'$. The camera sees
the light mirrored at a target point $P$ exactly when the straight line from $C'$ through $P$,
carried on past the plane, lands on the light. The part of the pattern the camera sees (its
image border traced back onto $\Pi$, lens distortion included, clipped to the pattern) therefore
maps, through $C'$, to a region of the light's plane: the **footprint**. Lines stay lines, so it
is a polygon. For a level target and a camera in the light's plane each point maps to $2P - C$,
and the footprint is the visible pattern doubled in size about the point under the camera; a
target tilted by $\alpha$ turns the mirrored axis by twice that angle: for a pupil in the light's
plane, $h$ below the target's centre, the point straight above the pupil mirrors to the light's
plane $h \tan 2\alpha$ off the pupil.

Three tiers, each stricter than the one before it fails:

1. **Dark field.** The footprint misses the emitting area: the camera sees no reflection of the
   light at all. The report gives the share of the footprint on the light (0 is a dark field).
2. **Edge-free veil.** The light is mirrored, but smoothly: no hard edge of the light lies in the
   footprint (a soft `edge_taper` has none), and the veil changes by little across one pattern
   pitch, relative to the veiled white ($|\nabla L_m|\cdot\text{pitch}/(L_w + L_m)$, at most 0.05
   by default).
3. **Contrast.** The mirrored radiance $L_m = R(\theta)\,L_\text{light}$ (Fresnel's reflectance
   of the cover's top face at the angle of view) adds the same amount to paper and ink. With
   $L_w$ and $L_b$ the paper's and the ink's radiance under the light (the print darkening of
   the previous section included), the contrast left is $(L_w + L_m)/(L_b + L_m)$; the tier
   asks for at least 2 everywhere in view. All three radiances scale with the light's power,
   so the contrast does not depend on it.

The report gives, per camera and capture, the footprint, its share on the light, the radii and
azimuths of the light it covers, whether a hard edge lies in it, the largest gradient, and the
lowest and median contrast against the unveiled one; per program, the share of views passing
each tier and the worst view. The footprint's farthest radius from the light's axis, at the worst
view, is the inner radius a ring light would need for a dark field there.

It is a geometric criterion on a clear cover: it ignores the light that bounces between the
cover's faces, anything mirrored other than the light, and the lens's own flare. An anti-glare
finish blurs the veil (see above); the criterion does not. Against the renderer the contrast it
predicts under a veil is a few percent high.

## What is not modelled

- **One wavelength.** The QE and the photon energy are taken at `wavelength_nm`; there is no
  spectral integration. The render's RGB is folded into one response (`rgb_weights`), which
  passes a grey radiance unchanged.
- **The lens's own falloff.** Mechanical vignetting by the barrel, pupil aberrations, and a
  real lens's measured relative illumination are not modelled; only the geometry above.
- **No veiling glare, no flare, no ghosting.**
- **No defocus, no diffraction, no MTF.** The images stay as sharp as the pinhole render.
- **No PRNU beyond the sensor model's**, and no dark-signal non-uniformity.

API: `etendue-core` `photometry` (`irradiance_per_radiance`, `relative_illumination`,
`electrons_per_radiance_s`), `PhysicalCamera::sensor_point`; `etendue-synth` `photometry`
(`Photometric`, `Exposure`, `CameraPhotometry`, `BrightTail`). Gate G24.2 checks the render path
against these closed forms.

**References:** [EMVA 1288](../references.md#emva1288); [Saunderson 1942](../references.md#saunderson1942); [Schmalz et al. 2011](../references.md#schmalz2011); [Ha et al. 2015](../references.md#ha2015); [Reh et al. 2014](../references.md#reh2014); [NI lighting guide (vendor note)](../references.md#ni-lighting); [Edmund Optics dome lights (vendor note)](../references.md#edmund-dome).
