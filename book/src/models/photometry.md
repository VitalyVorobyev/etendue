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
