# Stripe radiometry and SNR

A triangulation head measures where its laser stripe falls in the image, so the stripe has to
be bright enough to stand out of the sensor's noise and dim enough not to fill the pixels' wells.
Both depend on the laser's power, the exposure, the surface, the lens's aperture and the sensor.
etendue follows the light from the laser to the electrons in the pixel at the stripe's peak, at
every point of a head's window ([Triangulation heads](heads.md)), and inverts the chain for the
exposure or the laser power that reach a target SNR.

## The chain

The point is $(a, b)$ of the laser plane: $a$ along the line, $b$ along the central ray, at
distance $r = \sqrt{a^2 + b^2}$ from the laser along its ray.

**1. The line.** The laser's power $P$ spreads evenly along the line it draws on a flat surface
square to its central ray (a Powell-lens line), over the fan's half-angle $\theta$. At range $b$
the line is $2\,b\tan\theta$ long, so its power per unit length is

$$
\lambda = \frac{P}{2\,b\,\tan\theta} \quad [\mathrm{W/m}] .
$$

**2. Across the stripe.** The beam is Gaussian across the line, with the $1/e^2$ radius $w(r)$ of
a Gaussian beam focused at $r_0$ ([Laser line and stripe](../laser.md)):
$w(r) = w_0\sqrt{1 + ((r - r_0)/z_R)^2}$, $z_R = \pi w_0^2/\lambda_\mathrm{laser}$. The stripe's
peak irradiance carries the line's power per unit length,
$\int E_0\, e^{-2x^2/w^2}\,dx = E_0\, w\sqrt{\pi/2} = \lambda$:

$$
E_0 = \lambda\,\frac{\sqrt{2/\pi}}{w(r)} \quad [\mathrm{W/m^2}] .
$$

**3. The surface** is Lambertian with reflectance $\rho$ (0.5, a matte mid-grey, unless set;
white paper is about 0.8, black anodising about 0.05). It reflects radiance
$L = \rho E/\pi$ in every direction, so across the stripe the radiance integrates to $\rho\lambda/\pi$
per unit length.

**4. The lens** collects through its entrance pupil, of diameter $D = f/N$. From a point at
distance $R$ from the pupil, seen $\theta_c$ off the lens's axis, the pupil subtends

$$
\Omega = \frac{\pi D^2}{4}\,\frac{\cos\theta_c}{R^2} \quad [\mathrm{sr}] ,
$$

and the surface sends it light at $\theta_s$ to its normal (the surface faces the laser: its
normal is the central ray reversed), with the Lambertian factor $\cos\theta_s$. The collected
power goes as $1/N^2$.

**5. The pixel.** One pixel along the imaged stripe holds $\ell$ metres of it (the lateral
resolution, from the projection's Jacobian). Across, the imaged stripe is a Gaussian of $1/e^2$
radius $\omega = \tfrac12\sqrt{\text{beam}_\text{px}^2 + \text{blur}_\text{px}^2}$ in pixels (the
stripe width the map shows); the pixel centred on its peak, $\pm\frac12$ px, holds the share

$$
F = \operatorname{erf}\!\left(\frac{1}{\sqrt2\,\omega}\right),
$$

which tends to 1 for a stripe much thinner than a pixel and to $\sqrt{2/\pi}/\omega$ for a wide
one. The power into the peak pixel is

$$
\Phi = \frac{\rho}{\pi}\,\lambda\,\cos\theta_s\,\Omega\,\ell\,F \quad [\mathrm{W}] .
$$

**6. Electrons.** Over an exposure $t$, with the sensor's quantum efficiency at the laser's
wavelength $\eta$ (its `qe_curve` interpolated linearly, or its `peak_qe` without a curve), its
dark current $i_d$, read noise $\sigma_r$ and full well $W$:

$$
S = \eta\,\frac{\Phi\,t}{h c/\lambda_\mathrm{laser}}, \qquad
D = i_d\,t, \qquad
\sigma = \sqrt{S + D + \sigma_r^2}, \qquad
\mathrm{SNR} = \frac{S}{\sigma},
$$

shot noise on the signal and the dark electrons, and read noise. The pixel **saturates** when
$S + D \ge W$.

## What a target SNR needs

$S$ is proportional to the power and to the exposure, so the window's dimmest visible point sets
what a target SNR $k$ needs, and its brightest what saturates:

- **Exposure**, at this power: with $s = S/t$ the dimmest point's rate, the positive root of
  $s^2t^2 - k^2(s + i_d)\,t - k^2\sigma_r^2 = 0$.
- **Power**, at this exposure: the signal that gives $k$, $S_k = \tfrac12\big(k^2 +
  \sqrt{k^4 + 4k^2(D + \sigma_r^2)}\big)$, over the dimmest point's signal per watt.
- **Saturation**: the brightest point, $S_{\max}$ at the rate $s_{\max}$, fills its well at $t = W/(s_{\max} + i_d)$, or at the power
  $P\,(W - D)/S_{\max}$.

When the exposure the dimmest point needs saturates the brightest, no single exposure serves the
whole window: the stripe's brightness varies over it more than the sensor's range.

## In the studio

The Optics workspace's **Exposure** fold sets the exposure, the laser's power (from its library
part, `power_mw`), the surface's reflectance and the target SNR; the sensor's QE, full well, read
noise and dark current come from its library part. The map shows the **SNR** or the **Signal**
over the window, with the target SNR as a black contour and saturated points in magenta; the
**Stripe** figures give the dimmest and brightest points, the share that saturates, and the
exposure and power for the target and for saturation. **Exposure for SNR** and **Power for SNR**
apply them.

**The default head** of [Triangulation heads](heads.md), with the examples' parts (the IMX174's
QE curve gives 0.58 at 660 nm; 32,000 e⁻ well, 6 e⁻ read noise; the StingRay's 30 mW), exposed
100 µs on a mid-grey surface: the dimmest point gets 8,190 e⁻ (SNR 90), the brightest would get
76,900 e⁻ and 27 % of the window saturates. An SNR of 20 needs 5.3 µs (or 1.6 mW at 100 µs); the
brightest point saturates beyond 42 µs (or 12 mW): a 5–40 µs exposure serves the whole window.

## Assumptions and limits

- **One surface**: flat, square to the laser's central ray, and Lambertian. A tilted, glossy or
  translucent part reflects otherwise; speckle is not modelled.
- **Uniform line**: the power is even along the line on that surface (a Powell lens). A laser
  with a Gaussian fan is brighter at its centre.
- **Blur as a Gaussian**: the defocus disc and the Airy disc combine as Gaussians of those
  diameters, as the stripe width does. Lens transmission, vignetting beyond $\cos\theta_c$ and
  ambient light are left out (fold transmission into the reflectance).
- **The peak pixel**: the stripe centred on it and square to its edges; a stripe at an angle to
  the pixel grid, or between two pixels, spreads over more.
- **A known waist**: without the laser's beam waist the stripe's width, and so the radiometry, is
  unknown.

The chain is tested against hand calculations on three cases to a relative 10⁻⁹, and for its
scaling with power, exposure, reflectance, QE and $1/N^2$.

API: `etendue-core` `radiometry` (the closed forms) and `head` (`Head::stripe`, `stripe_map`,
`summarise_stripes`); `@etendue/wasm` `headStripeMap`, `headStripeSummary`.

**References:** [EMVA 1288](../references.md#emva1288).
