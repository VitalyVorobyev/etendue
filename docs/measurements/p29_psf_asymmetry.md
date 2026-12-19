# P29 step 3b: which lens effects a tilted camera's render lacks (study)

Code at commit `359cd77`. A study, not a gate: nothing in production changes, and no criterion
passes or fails.

**The question.** Renders of the tilted-sensor (Scheimpflug) cameras calibrate to pure-white
reprojection residuals. The real cameras do not: a private study of two captures of the six-camera
tilted rig (one with a coded ring grid, one with a plain one) and of a three-camera rig found
structure that repeats between captures. What is the smallest lens description that puts that
structure into a render?

The real signatures this study aims at (aggregate numbers of that study):

| | Signature | Real, six-camera tilted rig (coded / plain) | Real, three-camera rig |
|---|---|---|---|
| A | The lens is not central: the centre of projection moves along the lens axis with the field angle | e = −5.5 … −6.5 mm per tan²θ; worth 0.062 / 0.049 px | nothing |
| B | A centre bias along the gradient of the blur, κ·σ·∇σ | κ = −5.7 / −8.0 (−4.8 / −6.7 without A); worth 0.054 / 0.038 px | nothing |
| C | A centre bias in proportion to the blur, c·σ ("blur shift"), along the image's v | c_v = −0.02 … −0.10 / −0.2 … −0.33 | nothing |
| D | Residuals along v with opposite signs in near and far views, at the top of the image; near views pulled inward at the left and right edges | ±0.2 px; 0.2 px | not seen |

Two corrections to how these were handed to this study:

- The "−1.4 … −3" that κ was compared with is **not** an untilted rig's value. It is the table
  the ring detector (ringgrid) publishes for a Gaussian blur. The coded and the plain capture are
  both of the tilted rig. The untilted evidence is the three-camera rig, which has little blur
  (σ about 0.6 px) and shows none of A, B or C.
- "Sign change with depth" (D) is a statement about residuals after a calibration, which are zero
  on average for each camera: a bias that only grows with the blur also changes sign there.

## Verdict

1. **The pupil walk is confirmed as a one-parameter lens property and is enough for A.** A
   projection centre that moves by e_w = −6 mm per tan²θ, put into the exact image formation,
   comes back from the real study's fit as −5.9 … −6.1 mm, leaves a central camera 0.070 / 0.049 px
   of structured residual (real: 0.062 / 0.049 worth), pulls near views inward at the left and
   right edges by 0.06 px (real: 0.2, of which the walk and κ removed about half). On the untilted
   camera, with half the blur, it is 0.015 px. *Verified by simulation.*
2. **No symmetric aberration does anything.** Spherical aberration (±0.5, ±1.5 waves),
   astigmatism (±2) and field curvature (±2) on their own leave the detected centres where the
   ideal lens leaves them: |κ| ≤ 0.7, |c| ≤ 0.006, bias 0.03 px or less. *Verified by simulation.*
3. **Vignetting moves the spot a lot and the calibration not at all.** A pupil clipped off axis
   moves the spot's centroid by 0.1 … 0.3 σ, with the same sign on both sides of focus and more on
   the plain grid: it looks like C. But a clip that grows in proportion to the field angle is,
   to the calibration, a projection centre somewhere else on the axis: after the refit 0.02 px is
   left and c_v ≤ 0.008. A clip that only sets in off axis is read as a pupil walk (−5 mm for the
   case tried). So vignetting cannot be told from A, and does not give B or C. *Verified by
   simulation.*
4. **Coma is the only term that leaves a calibration something of the real kind, and it is not
   κ or c.** One wave of coma (at the field tan θ = 0.35: a flare 2 px long near the image
   corner) skews the spot (skew 0.45) and biases the centres by 0.25 px rms. Most of that is a
   change of focal length. After this study's stand-in for a calibration's refit, 0.055 … 0.072 px
   (coded) and 0.024 … 0.032 px (plain) are left per wave: larger on the coded grid, as the real
   captures' unexplained part is (0.083 / 0.053 px), with opposite signs in near and far views
   along v (0.03 … 0.05 px per wave; real ±0.2 px). The laws do not describe it: fitted to it, κ
   comes out between −6 and +3 and changes sign between the two grids, and |c_v| ≤ 0.04.
   *Verified by simulation, for one camera and eight views.*
5. **κ = −5 … −8 and the blur shift of 0.1 … 0.3 σ are not reproduced by any lens term tried, as
   a calibration would report them.** An ideal lens gives κ between 0 and −0.7 and |c| ≤ 0.003
   on the ring grids with the real detector; the walk, once it is in the model, κ = 0.0 ± 0.5 /
   −1.5 ± 0.2; vignetting and the symmetric aberrations nothing; coma no stable value. Against the *true* projection,
   coma and vignetting do give κ and c_v of the real sign and size (one wave of coma on the coded
   grid: κ = −7.7 ± 1.6, c_v = −0.04; a mild clip: c_v = −0.06 / −0.09), but those numbers are the
   focal-length-like and centre-like parts of the bias read through σ∇σ and σ, which on this rig
   are close to a linear and a V-shaped function of v; a calibration takes those parts as camera.
   What else could make the real values is listed under "What was not reproduced"; the first
   candidate is exactly that reading: κ and c soaking up a smooth field the camera model lacks.
6. **For production (step 3c):** add the pupil walk, one number per lens, default 0. It changes
   the projection and the ground truth, not the blur kernel, and costs nothing per pixel. Do not
   add Seidel terms to the production kernel: none of them is shown to be needed. Decide on coma
   after one end-to-end test with the reference (proposal below).

## Symbols

- **σ** (px): the blur of a feature, as the detector reports it: the standard deviation of the
  Gaussian the ring detector fits to a ring's edges (the square root of the mean of its fitted
  covariance's two diagonal terms). **∇σ** (px per px): its gradient over the image; here from a
  quadratic fitted to σ² over each view's features.
- **κ** (no unit): the coefficient of the bias `κ·σ·∇σ` (px): a centre drawn toward where the
  image is sharper (κ < 0) or blurrier (κ > 0).
- **c = (c_u, c_v)** (no unit): the blur shift, the coefficient of the bias `c·σ` (px). u and v
  are the image's columns and rows; the sensor is tilted about u, so the blur varies along v.
- **θ**: the field angle, between a point's chief ray and the lens axis; **t** = its two tangents.
- **e_w** (mm per tan²θ): the pupil walk. A point's chief ray crosses the lens axis at
  `z_E + e_w·tan²θ`, with z_E the paraxial entrance pupil; negative is toward the sensor.
- **W040, W131, W222, W220** (waves of 550 nm): the wavefront error of spherical aberration, coma,
  astigmatism and field curvature at the edge of the pupil and at the field tan θ = 0.35 (the
  image corner is at 0.38).
- **Spot**: the geometric image of a point, without diffraction: its centroid and σ are from its
  first and second moments, its skew from its third.
- **Truth**: where a feature's chief ray, through the walked pupil, meets the sensor.
  **Paraxial projection**: the same through the paraxial pupil, the central camera of a scene.
- **Near, far**: nearer than the plane in focus, and beyond it.

## Method

**The lens** (`etendue-synth`, `blur::reference`, feature `blur-reference`: gate and study code,
nothing renders with it). The exact reference of G25.2 samples the pupil and sends every ray of an
object point through its paraxial image. `RealLens` adds to that:

- third-order ray aberrations: the ray from pupil coordinate u (the unit disc) misses the paraxial
  image by `ε(u) = −(R/ρ′)·∇_u W`, with
  `W = W040 (u·u)² + W131 (u·τ)(u·u) + W222 (u·τ)² + W220 (τ·τ)(u·u)`, τ = t / 0.35, R the distance
  from the exit pupil to the image and ρ′ the exit pupil's radius; the ray then goes straight on
  to the sensor, tilted or not;
- the pupil walk: the bundle is centred `−e_w·tan²θ·t` off the axis in the entrance pupil's
  plane. Every ray still passes through the paraxial image, so a point in focus does not move and
  a defocused one moves with its bundle;
- vignetting: a second circular aperture of a given radius (in pupil radii) whose centre moves by
  a given number of pupil radii per unit tan θ clips the pupil.

Images are formed as in the existing reference, conserving flux: a pixel's value is the mean over
the pupil of the print's radiance where that pupil point's ray from the pixel meets the target,
times the area ratio of that map to the true projection. (Without the area ratio the same code
gave κ ≈ +1 on the ideal lens: the term matters.) Each feature is imaged on its own patch with
1 024 pupil points (Halton, with the square's eight symmetries), the diffraction Gaussian
(σ 0.14 px) and the pixel's box included.

**The cameras.** One camera of the six-camera ring of the examples library
(`examples/library/rigs/ring6_laser.json`: 8 mm at f/4, 6.9 µm pixels, 720 × 540, sensor tilted
−5° about u, focused at 0.15 m, 22.5° to the rig's axis), looking at eight target planes across
the rig's axis 95 to 200 mm ahead of the pupils, turned up to 8°; the detector's σ runs from 1 to
4 px across v. And the same lens and sensor **untilted**, looking at eight planes 105 to 210 mm
away slanted 20° (σ 1 to 2.6 px). The camera's distortion is not modelled (the study's subject is
the blur). For scale: the entrance pupil's radius is 1 mm, the working f-number 4.24, one wave of
spherical aberration is a marginal ray 2.7 px off, one wave of coma a flare 2.0 px long.

**The targets and the detector.** A coded ring grid and a plain one (pitch 10 mm, outer radius
3 mm), printed as calib-targets prints them. Every view is detected by calibration-rs's own
detector (`dataset_runner::detect_target`, the path `etendue real` and `etendue detect` use), ring
centres by ringgrid's photometric method with the blur measured, as the real captures were. Each
image is detected eight times with a dither of half a grey level and the medians are kept. Only
features the detector gives a σ are used (it gives none beyond a quarter of the ring's radius), as
in the real study.

**The laws**, fitted three ways to the same detections:

1. *Against the truth*: `detected − truth = c·σ + κ·σ∇σ`. What the blur does to the detector when
   the camera is known exactly.
2. *A central camera*: `detected − paraxial = c·σ + κ·σ∇σ + what a calibration can absorb`. The
   absorbing terms stand in for the refit: camera-fixed fields (focal length, principal point,
   k1, k2, the two perspective terms of a sensor tilt, the projection centre's place on the lens
   axis), and for every view the two moves of its target that look alike in each camera of a ring
   (along the rig's axis and about it).
3. *A central camera with a walk*: fit 2 plus `e·∂(projection)/∂e`, the real study's "walk + κ".

Errors quoted (±) are formal, features taken as independent: they are too small by the
correlation between neighbours.

## The null

| Camera | Target | Features with σ | Bias, px rms | c_u | c_v | κ (fit 1) | κ (fit 2) | Fitted walk, mm |
|---|---|---|---|---|---|---|---|---|
| tilted | coded | 177 | 0.025 | +0.002 | −0.001 | −0.2 ± 0.1 | −0.2 ± 0.5 | −0.16 ± 0.12 |
| tilted | plain | 136 | 0.005 | +0.000 | +0.001 | −0.0 ± 0.1 | −0.7 ± 0.2 | −0.05 ± 0.03 |
| untilted | coded | 173 | 0.004 | −0.001 | +0.001 | −0.3 ± 0.1 | −0.2 ± 0.1 | −0.03 ± 0.07 |
| untilted | plain | 163 | 0.003 | +0.000 | +0.000 | −0.6 ± 0.1 | −0.7 ± 0.2 | −0.07 ± 0.06 |

An ideal lens gives small κ, no blur shift and no walk on both cameras: the study does not invent
them. The spot's own centroid sits +0.005 σ (near) and −0.005 σ (far) off the chief ray along v on
the tilted camera: the known effect of the tilt (tan τ / 4N), too small to matter. The coded
grid's larger bias (0.025 px) is white: it is the detector's scatter on the most blurred rings.

The detector's published table (κ −1.4 … −3) is for a Gaussian blur whose width varies across a
ring. With the real detector on an exactly formed image of a uniform pupil this study finds −0.2
to −0.7. The private study's own simulation regressed −1.8 against the truth; it also carried a
radial inward field of 0.11 px (near) and 0.04 px (far) at the image edges. *Inferred, not
verified here:* that field has the size and the 1/distance² law of a ring's centre under the
station lens's strong distortion (k1 = −0.4, which this study leaves out; the estimate
2·k1·r·R² with R the ring's angular radius gives 0.12 px at the edge for near views), and a
regression of it on σ∇σ would read as a negative κ.

## One term at a time, and combinations

Tilted camera, fit 1 (against the truth) and fits 2 and 3 (what a calibration would report); the
complete tables are at the end.

| Lens | Target | Bias, px rms | c_v (fit 1) | κ (fit 1) | Central camera's residual, px rms | c_v (fit 2) | κ (fit 2) | Fitted walk, mm | κ (fit 3) | Left after fit 3, px |
|---|---|---|---|---|---|---|---|---|---|---|
| ideal | coded | 0.025 | −0.001 | −0.2 ± 0.1 | 0.024 | −0.001 | −0.2 ± 0.5 | −0.16 ± 0.12 | −0.2 ± 0.5 | 0.023 |
| ideal | plain | 0.005 | +0.001 | −0.0 ± 0.1 | 0.004 | −0.003 | −0.7 ± 0.2 | −0.05 ± 0.03 | −0.7 ± 0.2 | 0.004 |
| ideal | chessboard | 0.032 | +0.004 | +0.0 ± 0.1 | 0.031 | +0.006 | +0.1 ± 0.3 | −0.08 ± 0.05 | +0.1 ± 0.3 | 0.031 |
| walk −6 mm | coded | 0.026 | −0.006 | −0.6 ± 0.2 | 0.070 | +0.005 | −2.5 ± 1.4 | −6.08 ± 0.12 | +0.0 ± 0.5 | 0.023 |
| walk −6 mm | plain | 0.010 | −0.004 | −0.6 ± 0.2 | 0.049 | −0.015 | −3.2 ± 2.1 | −5.93 ± 0.04 | −1.5 ± 0.2 | 0.005 |
| vignette 1.0 / +0.5 | coded | 0.152 | −0.057 | −1.1 ± 0.8 | 0.019 | −0.006 | −0.1 ± 0.4 | −0.43 ± 0.09 | +0.1 ± 0.4 | 0.018 |
| vignette 1.0 / +0.5 | plain | 0.155 | −0.089 | −6.3 ± 2.6 | 0.010 | −0.008 | −0.9 ± 0.4 | −0.35 ± 0.07 | −0.7 ± 0.4 | 0.009 |
| vignette 1.0 / +1.0 | coded | 0.342 | −0.134 | −4.0 ± 2.1 | 0.021 | +0.000 | −0.5 ± 0.5 | −0.40 ± 0.10 | −0.3 ± 0.5 | 0.020 |
| vignette 1.0 / +1.0 | plain | 0.348 | −0.296 | −28.6 ± 6.6 | 0.010 | −0.001 | −0.4 ± 0.5 | −0.40 ± 0.07 | −0.4 ± 0.5 | 0.010 |
| vignette 1.0 / +1.5 | coded | 0.514 | −0.264 | −14.9 ± 4.5 | 0.024 | −0.003 | +0.2 ± 0.8 | +0.45 ± 0.12 | +0.5 ± 0.8 | 0.024 |
| vignette 1.0 / +1.5 | plain | 0.538 | −0.496 | −52.1 ± 8.8 | 0.014 | −0.004 | +0.3 ± 0.7 | +0.43 ± 0.09 | +0.4 ± 0.6 | 0.013 |
| vignette 1.0 / −1.5 | coded | 0.532 | +0.230 | +10.0 ± 3.7 | 0.023 | −0.003 | −0.3 ± 0.6 | −0.29 ± 0.11 | −0.2 ± 0.6 | 0.022 |
| vignette 1.0 / −1.5 | plain | 0.522 | +0.383 | +34.5 ± 7.1 | 0.014 | −0.003 | −1.2 ± 0.6 | −0.46 ± 0.08 | −1.2 ± 0.6 | 0.013 |
| vignette 1.2 / +1.5 | coded | 0.170 | −0.052 | −2.0 ± 1.0 | 0.062 | +0.012 | −1.1 ± 1.3 | −5.08 ± 0.11 | +0.5 ± 0.5 | 0.022 |
| vignette 1.2 / +1.5 | plain | 0.167 | −0.096 | −8.6 ± 2.9 | 0.042 | +0.015 | +0.3 ± 1.8 | −4.84 ± 0.10 | −0.1 ± 0.6 | 0.013 |
| spherical +0.5 | coded | 0.021 | −0.001 | −0.3 ± 0.2 | 0.019 | +0.001 | +0.1 ± 0.5 | −0.46 ± 0.11 | +0.1 ± 0.5 | 0.019 |
| spherical +0.5 | plain | 0.006 | +0.006 | +0.5 ± 0.1 | 0.004 | −0.001 | −0.4 ± 0.3 | +0.07 ± 0.04 | −0.4 ± 0.3 | 0.004 |
| spherical −0.5 | coded | 0.021 | −0.000 | −0.1 ± 0.1 | 0.020 | +0.001 | −0.1 ± 0.4 | +0.08 ± 0.09 | −0.1 ± 0.4 | 0.020 |
| spherical −0.5 | plain | 0.006 | −0.001 | −0.3 ± 0.1 | 0.005 | −0.005 | −0.6 ± 0.2 | −0.03 ± 0.03 | −0.6 ± 0.2 | 0.005 |
| spherical +1.5 | coded | 0.021 | −0.002 | −0.6 ± 0.3 | 0.018 | −0.002 | −0.5 ± 0.6 | −0.32 ± 0.11 | −0.5 ± 0.6 | 0.017 |
| spherical +1.5 | plain | 0.007 | −0.000 | −0.2 ± 0.1 | 0.005 | +0.002 | −0.4 ± 0.2 | −0.02 ± 0.04 | −0.4 ± 0.2 | 0.005 |
| spherical −1.5 | coded | 0.007 | −0.001 | +0.3 ± 0.0 | 0.006 | −0.004 | +0.6 ± 0.2 | −0.03 ± 0.03 | +0.6 ± 0.2 | 0.006 |
| spherical −1.5 | plain | 0.005 | +0.001 | −0.1 ± 0.0 | 0.004 | +0.002 | −0.2 ± 0.1 | −0.01 ± 0.02 | −0.2 ± 0.1 | 0.004 |
| coma +1 | coded | 0.250 | +0.025 | +5.5 ± 1.3 | 0.072 | −0.007 | +2.7 ± 1.7 | −0.22 ± 0.36 | +2.6 ± 1.7 | 0.072 |
| coma +1 | plain | 0.292 | +0.113 | +21.1 ± 4.3 | 0.032 | −0.038 | −2.4 ± 1.2 | −0.52 ± 0.21 | −2.6 ± 1.1 | 0.030 |
| coma −1 | coded | 0.245 | −0.038 | −7.7 ± 1.6 | 0.055 | +0.009 | −2.8 ± 1.2 | +0.45 ± 0.31 | −2.9 ± 1.2 | 0.052 |
| coma −1 | plain | 0.297 | −0.089 | −17.9 ± 5.3 | 0.024 | +0.013 | +0.3 ± 1.1 | −0.02 ± 0.18 | +0.4 ± 1.1 | 0.023 |
| coma +3 | coded | 0.796 | +0.126 | +29.0 ± 6.6 | 0.191 | −0.019 | +16.8 ± 4.4 | −2.60 ± 1.02 | +17.8 ± 4.3 | 0.181 |
| coma +3 | plain | 0.870 | +0.321 | +70.5 ± 18.3 | 0.101 | −0.031 | +2.7 ± 4.7 | +1.01 ± 0.72 | +2.0 ± 4.7 | 0.100 |
| coma −3 | coded | 0.714 | −0.026 | −10.8 ± 7.4 | 0.191 | +0.053 | −6.4 ± 4.7 | −0.48 ± 1.11 | −6.3 ± 4.7 | 0.185 |
| coma −3 | plain | 0.817 | +0.341 | +34.3 ± 17.7 | 0.108 | +0.015 | −4.9 ± 5.5 | −1.08 ± 0.84 | −5.0 ± 5.5 | 0.106 |
| astigmatism +2 | coded | 0.025 | −0.000 | −0.3 ± 0.1 | 0.022 | −0.000 | −0.1 ± 0.5 | −0.17 ± 0.12 | −0.1 ± 0.5 | 0.022 |
| astigmatism +2 | plain | 0.012 | −0.001 | −0.5 ± 0.1 | 0.007 | −0.003 | −0.7 ± 0.2 | +0.11 ± 0.05 | −0.7 ± 0.2 | 0.007 |
| astigmatism −2 | coded | 0.023 | −0.002 | −0.2 ± 0.1 | 0.021 | −0.000 | +0.1 ± 0.3 | +0.13 ± 0.10 | −0.0 ± 0.3 | 0.021 |
| astigmatism −2 | plain | 0.008 | −0.005 | −0.7 ± 0.1 | 0.006 | −0.006 | −0.6 ± 0.2 | −0.12 ± 0.04 | −0.6 ± 0.2 | 0.006 |
| curvature +2 | coded | 0.031 | −0.002 | −0.5 ± 0.2 | 0.027 | +0.003 | +0.4 ± 0.5 | −0.21 ± 0.14 | +0.5 ± 0.5 | 0.026 |
| curvature +2 | plain | 0.011 | −0.001 | −0.5 ± 0.1 | 0.007 | +0.002 | −0.3 ± 0.2 | +0.12 ± 0.05 | −0.2 ± 0.2 | 0.007 |
| curvature −2 | coded | 0.015 | −0.001 | +0.1 ± 0.1 | 0.014 | +0.001 | +0.1 ± 0.2 | +0.03 ± 0.07 | +0.1 ± 0.2 | 0.014 |
| curvature −2 | plain | 0.011 | −0.004 | −0.6 ± 0.1 | 0.008 | −0.004 | −0.5 ± 0.2 | −0.12 ± 0.06 | −0.5 ± 0.2 | 0.008 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | coded | 0.329 | +0.223 | +26.9 ± 1.4 | 0.104 | −0.025 | +1.3 ± 2.6 | −3.57 ± 0.70 | +1.5 ± 2.5 | 0.098 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | plain | 0.436 | +0.371 | +49.1 ± 1.5 | 0.051 | +0.007 | +4.8 ± 1.8 | −4.93 ± 0.31 | +4.3 ± 1.3 | 0.036 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | coded | 0.120 | −0.056 | −6.1 ± 0.8 | 0.070 | +0.015 | −1.4 ± 1.6 | −5.68 ± 0.31 | −0.1 ± 1.1 | 0.045 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | plain | 0.141 | −0.110 | −13.6 ± 1.1 | 0.054 | −0.040 | −5.6 ± 1.8 | −6.38 ± 0.19 | −1.8 ± 0.8 | 0.022 |
| two terms: walk −6 mm + coma −1 | coded | 0.269 | −0.028 | −6.8 ± 1.7 | 0.079 | +0.014 | −6.2 ± 1.4 | −5.10 ± 0.29 | −3.9 ± 1.0 | 0.051 |
| two terms: walk −6 mm + coma −1 | plain | 0.288 | +0.113 | +9.3 ± 6.0 | 0.051 | +0.039 | +3.1 ± 2.4 | −5.65 ± 0.22 | +3.5 ± 1.2 | 0.026 |
| coma −1 + curvature +1 | coded | 0.250 | −0.148 | −19.9 ± 1.7 | 0.061 | +0.026 | +0.8 ± 1.6 | −0.83 ± 0.39 | +0.7 ± 1.6 | 0.058 |
| coma −1 + curvature +1 | plain | 0.289 | −0.417 | −55.8 ± 2.1 | 0.020 | −0.007 | −2.0 ± 0.9 | +0.23 ± 0.17 | −2.2 ± 1.0 | 0.020 |
| black clipped at 0.06 (ideal lens) | coded | 0.026 | −0.001 | −0.1 ± 0.2 | 0.025 | −0.000 | −0.1 ± 0.5 | −0.11 ± 0.13 | −0.0 ± 0.6 | 0.024 |
| black clipped at 0.06 (ideal lens) | plain | 0.006 | +0.003 | +0.2 ± 0.1 | 0.005 | +0.003 | +0.1 ± 0.2 | −0.02 ± 0.04 | +0.1 ± 0.2 | 0.005 |
| black clipped at 0.15 (ideal lens) | coded | 0.054 | −0.006 | −0.3 ± 0.6 | 0.046 | +0.001 | −0.8 ± 2.4 | +0.04 ± 0.45 | −0.7 ± 2.5 | 0.045 |
| black clipped at 0.15 (ideal lens) | plain | 0.017 | −0.001 | −0.3 ± 0.4 | 0.015 | +0.058 | +5.4 ± 0.6 | +0.40 ± 0.11 | +5.7 ± 0.6 | 0.011 |
| gamma 0.7 (ideal lens) | coded | 0.034 | +0.004 | −0.2 ± 0.2 | 0.030 | +0.006 | −0.1 ± 0.8 | −0.51 ± 0.18 | +0.2 ± 0.7 | 0.030 |
| gamma 0.7 (ideal lens) | plain | 0.018 | −0.011 | −1.2 ± 0.3 | 0.017 | −0.026 | −3.8 ± 0.7 | +0.01 ± 0.14 | −3.8 ± 0.7 | 0.015 |
| black clipped at 0.15 (walk −6 mm) | coded | 0.054 | −0.016 | −1.3 ± 0.6 | 0.069 | +0.047 | +1.0 ± 3.7 | −5.83 ± 0.43 | +0.5 ± 2.6 | 0.044 |
| black clipped at 0.15 (walk −6 mm) | plain | 0.017 | −0.009 | −1.0 ± 0.4 | 0.039 | +0.051 | +2.9 ± 2.1 | −6.04 ± 0.14 | +3.2 ± 0.7 | 0.012 |

Reading it:

- **Walk.** Against the truth the walk is no bias at all (the truth includes it). A central
  camera is left with 0.070 / 0.049 px, the fit returns the walk within 0.1 mm and the residual
  goes back to the ideal lens's. Without the walk in the model κ reads −2.5 ± 1.4 / −3.2 ± 2.1
  and with it 0.0 ± 0.5 / −1.5 ± 0.2: the walk leaks a little into κ, it does not make the real
  −5 … −8. On the untilted camera the walk is 0.015 px to a central camera and comes back as
  −5.3 / −5.5 mm.
- **Vignetting.** Fit 1 shows what the spot does (c_v −0.06 … −0.50, growing with the clip, the
  plain grid about twice the coded one). Fit 2 shows what is left of it: nothing, or a walk.
- **Coma.** The bias against the truth is large (0.25 px for one wave) because the centroid of a
  comatic spot is displaced in proportion to the field, which is a focal length. Fit 1 reads
  that displacement through σ∇σ (close to linear in v on this camera) as κ, with the coma's sign
  on the coded grid (+5.5 / −7.7 for ±1 wave, c_v +0.03 / −0.04) and without a stable sign on
  the plain one (−18 for −1 wave alone, +9 with the walk added; +70 and +34 for ±3 waves): it is
  not a property of the blur. The refit takes the focal length and leaves 0.055 … 0.072 px
  (coded) and 0.024 … 0.032 px (plain) for one wave. That remainder has opposite signs near and
  far along v (−0.035 / +0.014 px at the top and −0.032 / +0.030 px at the bottom for +1 wave,
  mirrored for −1), a tenth to a fifth of the real ±0.2 px; three waves leave 0.19 / 0.10 px and
  profiles of 0.07 … 0.13 px. κ from fits 2 and 3 changes sign between the coded and the plain
  grid and does not mirror with the coma's sign: it is not a description of what coma leaves.
  On the untilted camera one wave leaves 0.021 / 0.006 px: coma needs the blur to vary across
  the image to show.
- **Coma with field curvature** is several times stronger against the truth than coma alone
  (κ −20 / −56, c_v −0.15 / −0.42 for −1 wave with +1 wave of curvature), and after the refit no
  stronger (0.061 / 0.020 px): the curvature changes the distortion-like part.
- **A sensor that is not linear** behind an ideal lens (a black level clipped at 0.06 or 0.15 of
  the paper's level, a gamma of 0.7): no effect on the coded grid; on the plain grid κ = +5.4 ± 0.6
  and c_v = +0.06 (clipped at 0.15) and κ = −3.8 ± 0.7, c_v = −0.03 (gamma) in fit 2, and the
  detector loses half of the coded rings at the stronger clip. A target-dependent κ
  of the real size can come from the sensor's response. The real cameras do clip at code 0
  (`p29_real_noise.md`), which is the positive sign, not the real one.

## The smallest model

| Parameter | Value | Size | Reproduces | Does not |
|---|---|---|---|---|
| Pupil walk e_w | −6 mm per tan²θ | the centre moves 0.74 mm toward the sensor at the image corner; the bundle 0.26 pupil radii off axis | A in full (value recovered, 0.070 / 0.049 px to a central camera against 0.062 / 0.049 real, 0.015 px on the untilted camera with half the blur); the inward pull of near views at the left and right edges, 0.06 of the real 0.2 px | B, C, the profile along v of D |
| Coma W131 (optional, not verified as the cause) | about 1 wave at tan θ = 0.35; the sign is not determined | a flare 2 px long near the corner | structure a central calibration cannot absorb, of the size class of the real unexplained part (0.02 … 0.07 px per wave, real 0.083 / 0.053 px), larger on the coded grid, with opposite signs near and far along v | B and C; the size of D (0.03 … 0.05 px per wave against ±0.2 px: it would take three or more waves, a flare of 6 px) |

**B and C have no lens parameter in this model.** The smallest lens description this study can
stand behind is the walk alone.

Both magnitudes are plausible for an 8 mm lens used at f/4 at 0.15 m, far from the distance it
was designed for: a pupil aberration of under a millimetre at the corner, and a wave of coma
(*plausibility is a judgement, not a measurement; no lens prescription was available*).

What each term contributes: the walk is the non-central part and nothing else; coma is the only
source of a skewed spot and of a remainder that follows the blur; field curvature, spherical
aberration and astigmatism only change how large the blur is where; vignetting is a projection
centre in another place, or a walk.

## What was not reproduced

- **κ = −5 … −8 as a calibration reports it.** Not by the walk (0.0 ± 0.5 / −1.5 ± 0.2 once the
  walk is in the model), not by vignetting, not by any symmetric aberration, not stably by coma.
- **The blur shift of −0.02 … −0.10 (coded) and −0.2 … −0.33 (plain).** After the refit every
  lens here gives |c_v| ≤ 0.04, and no lens gives the plain grid three times the coded one.
- **The ±0.2 px profile along v.** One wave of coma gives 0.03 … 0.05 px, three waves about 0.1.

What else could make them, in the order this study would test:

1. *An unmodelled camera-fixed field leaking into κ and c.* With a poorer stand-in for the refit
   (focal length, principal point, k1, k2 only: `P29_REFIT=intrinsics`) the walk alone reads as
   κ = −6.6 (coded) and −21.8 (plain) and c_v = −0.11 and −0.21, and a mild clip of the pupil as
   κ = −4.8 and −14.0, c_v = −0.09 and −0.14: the real signs, the real order of size, and the
   plain grid stronger. A stronger clip (radius 1.0, +1.0 per tan θ) reads there as a walk of
   −6.8 mm with κ = −3.1 / −6.9 and c_v = −0.06 / −0.07 left over, close to the real "walk + κ"
   fit; all of it goes when the stand-in may also move the projection centre along the axis and
   tilt the sensor. So κσ∇σ and cσ are good at soaking up any smooth field a camera model lacks
   on this geometry, where σ varies along v only, and they do it more on the plain grid. The
   real captures keep 0.083 / 0.053 px of camera-fixed residual after the walk and κ: whatever
   that is may be what κ and c are fitting. *The leak is verified by simulation; that it is what
   happens in the real calibration is inferred, not tested.*
2. *Coma in a joint calibration.* This study's stand-in may absorb more or less than the real
   solve: it has 24 free terms for 120 to 180 features of one camera, where the real calibration
   has six cameras and all views sharing them. The test is the end-to-end one proposed below.
3. *The sensor's response* (above): real-sized κ on the plain grid only.
4. *Lens distortion over a ring's extent* (the null's last paragraph), which this study left out.
5. Not lens effects, and not this study's subject: the display's bow and per-marker errors, the
   cover.

## What is not identifiable

- **Walk against vignetting**: a clip that sets in off axis is read as a walk of the same sign.
  Centres cannot separate them; the illumination's fall-off toward the corners can (the clip that
  imitates −5 mm passes 96 % of the light on average).
- **A walk's constant part**: a bundle centred off axis in proportion to the field angle is a
  projection centre elsewhere on the axis. Only the tan²θ part is a lens property a calibration
  can see.
- **Coma's field-proportional part** against the focal length, and with it the sign of the coma
  from κ and c.
- **κ against a view's pose in a single camera.** σ² is close to a quadratic over an image, so
  σ∇σ is close to linear: a pose change absorbs it. In a rig only the rigid geometry between
  cameras holds κ. The fits here give each view two pose terms, not six.
- **Spherical aberration, astigmatism and curvature** from centres at all: they change σ, which
  the blur calibration (`etendue real blur`) already fits as a floor and a focus plane.

## Limits

- One camera, eight views, no noise beyond the dither; a calibration is stood in for by a linear
  fit, not run. The stand-in's choice changes κ and c of fits 2 and 3 by more than their formal
  errors (the first candidate above): they are the least certain numbers here. Fit 1 has three
  terms and absorbs nothing: it is exact about the detector's error and says nothing about what a
  calibration would keep of it.
- The pupil is filled uniformly; the lens's maps are local to a feature (a homography per pupil
  point over a feature's cell); no distortion; third order only, no chromatic effects.
- The untilted control is the same lens with the tilt removed, not the three-camera rig.
- The chessboard was run for the ideal lens and the sensor responses only (κ = 0.0 ± 0.1 on the
  tilted camera, +1.0 ± 0.3 on the untilted one, 0.02 … 0.03 px rms; no effect of the response).

## Proposal for step 3c

**1. The pupil walk, in `etendue-optics`.** `Lens` gets one field,

```rust
/// The pupil walk: a chief ray at field angle θ crosses the lens axis at the entrance pupil
/// plus `pupil_walk_m · tan²θ`, metres, positive toward the object. 0: a central lens.
pub pupil_walk_m: f64,          // `Lens::with_pupil_walk_m`, default 0.0
```

and `CameraOptics` two functions: `chief_ray(point) -> (centre on the axis, direction)` and
`walk_shift_px(point) -> Vector2` (the truth minus the paraxial projection, on the tilted sensor;
`RealLens::chief_pixel − paraxial_pixel` of the reference, closed form: the bundle's centre
`−e_w·tan²θ·t/ρ` times the defocus footprint's linear map). With the default every existing
number is unchanged bit for bit. `libm` only, as the rest of the crate.

**2. Projection and ground truth.** The derived pinhole of a scene camera stays the paraxial one
(calibration-rs has no non-central camera, and `params` is checked against it at 1e-9). The walk
is a displacement added after it, which needs the point's depth:

- ground truth (`etendue-synth`, where features are projected): `pixel = pinhole(point) +
  walk_shift_px(point)`; the truth is then what a perfect detector sees, and a central
  calibration of the render shows the walk as the real ones do;
- the laser's ground truth and the stripe compositor take the same shift;
- the image: the render (Blender's camera is central) is displaced by the same field. In
  `etendue-synth::blur` every pixel already has a depth and a PSF with a centroid offset
  (`PsfField::set`), and the operator scatters each pixel's light to that centroid: the walk's
  shift is added to the offset. No new pass, no cost per pixel beyond one closed-form evaluation
  per pixel when the field is filled (as the defocus footprint today).

The kernel's shape does not change: the walk moves the bundle, not its outline.

**3. The gate (in the style of G25.2).** Production against the reference with a walk of −6 mm on
the station camera: (a) ground truth against `RealLens::chief_pixel`, 1e-6 px; (b) the detected
centres of the production image against the reference image's: G25.2's criteria (common shift,
residual RMS ≤ 0.01 px, median σ within 5 %, the same features found); (c) the walk fitted by
this study's fit 3 to the production image within 0.3 mm of the one set (the reference's own
images give −5.9 … −6.1 for −6); (d) with `pupil_walk_m = 0`, G25.2 and G0.1 unchanged.

**4. Coma: decide after one test.** Before any Seidel term goes into the production kernel
(a skewed kernel needs the spot's third moments, a new shape family and a new accuracy gate),
render the six-camera station at calibration-like poses *with the reference* (this study's
per-feature images, six cameras, all views; about a minute per image) for the lens
"walk −6 mm, coma ±1" and run `etendue real calibrate` and the private study's fits on it. If
the structure coma leaves there has the real captures' size and shape, coma goes into
production; if not, it stays out. Either way that run also answers whether κ and c of the real
size appear from a field the calibration's camera lacks (the first candidate above), because it
is a real solve and not a stand-in.

**The owner's decisions.**

| Decision | Alternatives | Recommendation |
|---|---|---|
| What step 3c ships | (a) the walk only; (b) the walk and a skewed kernel for coma; (c) the walk and a vignetting clip | (a). It is the verified part, one parameter, no kernel change. (c) adds nothing a calibration can see. |
| Where the image takes the walk when the blur is off | (a) the blur operator with a zero-width kernel; (b) a depth-dependent warp in the remap; (c) not at all (walk only with blur on) | (a): one code path, flux conserved. |
| Whether ground truth includes the walk | (a) yes; (b) no, the walk is the detector's bias | (a): the walk is geometry. With (b) every truth comparison would show it as an error. |
| The station lens's value | (a) −6 mm from the private study; (b) 0 until a lens is measured | (a), stated as taken from the real captures' fit, in the library's lens component. |
| Whether calibration-rs gets a non-central camera | an upstream change (CLAUDE.md constraint 1) | Not for 3c: the render needs the walk; the calibration only needs it to *explain* a real run, which is the private study's subject. |
| The coma test of item 4 | run it in 3c, or defer | Run it: an hour of compute replaces this study's weakest part (the stand-in) with a real solve. |

## Reproduce

```bash
P29_TARGETS=ring cargo test --release -p etendue-cli --test p29_psf_study p29_psf_study -- --ignored --nocapture   # render, detect, fit
cargo test --release -p etendue-cli --test p29_psf_study p29_psf_laws -- --ignored --nocapture                     # the tables again from the kept features
cargo test -p etendue-synth --all-features --lib blur::reference                                                  # the lens model's own tests
```

About two minutes per lens and camera on eight cores, both ring grids. The tables here were made
one lens per process (`P29_LENSES="coma +1"`, and so on; `P29_CELLS` selects the camera): every
lens on the tilted camera, and on the untilted one the lenses its tables list. A first run of all
lenses in one process stopped making progress after fourteen cases, with the processor busy; the
cause was not found and it did not happen again with one lens per process.

## Complete tables

Columns of the first table of each camera: features with a σ / found / in the frame; the
detector's σ (median / largest); the fraction of the pupil that passes; the spot's centroid minus
the truth in units of its σ, along v and along the image's radius (outward positive), each near /
far; the spot's skew along the radius; the bias (detected − truth); fit 1. Second table: the
central camera's residual after the absorbing terms alone; its mean along v in the top and bottom
30 % of the image and toward the centre in the left and right 20 %, each for the three nearest /
three farthest views; fit 2; fit 3. Lens values are waves except the walk (mm per tan²θ);
"vignette r / s" is a clip of radius r pupil radii whose centre moves s pupil radii per unit
tan θ. `NaN`: no feature there.

### Tilted ring camera: the spot, and the detector against the truth (fit 1)

| Lens | Target | With σ / found / in frame | σ median / largest, px | Pupil passed | Centroid/σ along v, near / far | Centroid/σ radial, near / far | Radial skew | Bias, px rms | c_u | c_v | κ | Left, px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ideal | coded ring grid | 177 / 177 / 237 | 1.36 / 3.76 | 1.00 | +0.005 / −0.005 | +0.003 / +0.002 | +0.006 | 0.025 | +0.002 | −0.001 | −0.2 ± 0.1 | 0.025 |
| ideal | plain ring grid | 136 / 136 / 237 | 1.65 / 3.50 | 1.00 | +0.005 / −0.005 | +0.004 / +0.002 | +0.006 | 0.005 | +0.000 | +0.001 | −0.0 ± 0.1 | 0.004 |
| ideal | chessboard | 901 / 913 / 962 | 1.36 / 3.65 | 1.00 | +0.005 / −0.005 | +0.002 / +0.002 | +0.006 | 0.032 | +0.000 | +0.004 | +0.0 ± 0.1 | 0.031 |
| walk −6 mm | coded ring grid | 177 / 177 / 237 | 1.37 / 3.68 | 1.00 | +0.005 / −0.005 | +0.003 / +0.002 | +0.007 | 0.026 | +0.002 | −0.006 | −0.6 ± 0.2 | 0.025 |
| walk −6 mm | plain ring grid | 133 / 133 / 237 | 1.70 / 3.53 | 1.00 | +0.005 / −0.005 | +0.004 / +0.002 | +0.007 | 0.010 | +0.000 | −0.004 | −0.6 ± 0.2 | 0.010 |
| vignette 1.0 / +0.5 | coded ring grid | 186 / 186 / 237 | 1.35 / 3.71 | 0.95 | −0.056 / −0.038 | −0.095 / +0.090 | +0.005 | 0.152 | −0.002 | −0.057 | −1.1 ± 0.8 | 0.123 |
| vignette 1.0 / +0.5 | plain ring grid | 134 / 134 / 237 | 1.66 / 3.41 | 0.95 | −0.092 / −0.038 | −0.129 / +0.088 | +0.004 | 0.155 | −0.002 | −0.089 | −6.3 ± 2.6 | 0.131 |
| vignette 1.0 / +1.0 | coded ring grid | 186 / 186 / 237 | 1.33 / 3.71 | 0.88 | −0.131 / −0.081 | −0.217 / +0.202 | +0.003 | 0.342 | +0.001 | −0.134 | −4.0 ± 2.1 | 0.282 |
| vignette 1.0 / +1.0 | plain ring grid | 133 / 133 / 237 | 1.63 / 3.40 | 0.88 | −0.205 / −0.083 | −0.276 / +0.197 | +0.003 | 0.348 | −0.005 | −0.296 | −28.6 ± 6.6 | 0.286 |
| vignette 1.0 / +1.5 | coded ring grid | 178 / 178 / 237 | 1.28 / 3.47 | 0.82 | −0.211 / −0.125 | −0.322 / +0.312 | +0.001 | 0.514 | −0.001 | −0.264 | −14.9 ± 4.5 | 0.416 |
| vignette 1.0 / +1.5 | plain ring grid | 137 / 137 / 237 | 1.58 / 3.43 | 0.82 | −0.316 / −0.136 | −0.412 / +0.315 | +0.001 | 0.538 | −0.001 | −0.496 | −52.1 ± 8.8 | 0.425 |
| vignette 1.0 / −1.5 | coded ring grid | 176 / 176 / 237 | 1.35 / 3.46 | 0.82 | +0.221 / +0.118 | +0.347 / −0.310 | +0.008 | 0.532 | +0.006 | +0.230 | +10.0 ± 3.7 | 0.438 |
| vignette 1.0 / −1.5 | plain ring grid | 148 / 148 / 237 | 1.45 / 3.39 | 0.82 | +0.294 / +0.112 | +0.410 / −0.305 | +0.008 | 0.522 | +0.001 | +0.383 | +34.5 ± 7.1 | 0.421 |
| vignette 1.2 / +1.5 | coded ring grid | 187 / 187 / 237 | 1.33 / 3.74 | 0.96 | −0.050 / −0.031 | −0.084 / +0.072 | +0.018 | 0.170 | +0.002 | −0.052 | −2.0 ± 1.0 | 0.153 |
| vignette 1.2 / +1.5 | plain ring grid | 135 / 135 / 237 | 1.69 / 3.46 | 0.96 | −0.093 / −0.030 | −0.128 / +0.067 | +0.021 | 0.167 | −0.000 | −0.096 | −8.6 ± 2.9 | 0.153 |
| spherical +0.5 | coded ring grid | 173 / 173 / 237 | 1.74 / 3.89 | 1.00 | +0.005 / −0.005 | +0.003 / +0.001 | +0.005 | 0.021 | −0.000 | −0.001 | −0.3 ± 0.2 | 0.021 |
| spherical +0.5 | plain ring grid | 118 / 118 / 237 | 2.16 / 3.71 | 1.00 | +0.005 / −0.005 | +0.003 / +0.001 | +0.005 | 0.006 | +0.000 | +0.006 | +0.5 ± 0.1 | 0.004 |
| spherical −0.5 | coded ring grid | 174 / 174 / 237 | 1.20 / 3.80 | 1.00 | +0.005 / −0.005 | +0.003 / +0.002 | +0.007 | 0.021 | +0.001 | −0.000 | −0.1 ± 0.1 | 0.021 |
| spherical −0.5 | plain ring grid | 135 / 135 / 237 | 1.25 / 3.26 | 1.00 | +0.005 / −0.005 | +0.004 / +0.003 | +0.008 | 0.006 | +0.000 | −0.001 | −0.3 ± 0.1 | 0.006 |
| spherical +1.5 | coded ring grid | 176 / 176 / 237 | 2.19 / 4.43 | 1.00 | −0.003 / −0.005 | −0.001 / +0.001 | +0.000 | 0.021 | +0.002 | −0.002 | −0.6 ± 0.3 | 0.020 |
| spherical +1.5 | plain ring grid | 131 / 131 / 237 | 2.53 / 4.25 | 1.00 | −0.004 / −0.005 | −0.003 / +0.001 | −0.002 | 0.007 | +0.000 | −0.000 | −0.2 ± 0.1 | 0.005 |
| spherical −1.5 | coded ring grid | 183 / 183 / 237 | 1.03 / 4.70 | 1.00 | +0.005 / −0.000 | +0.002 / +0.002 | +0.008 | 0.007 | −0.001 | −0.001 | +0.3 ± 0.0 | 0.006 |
| spherical −1.5 | plain ring grid | 142 / 142 / 237 | 1.03 / 2.42 | 1.00 | +0.005 / −0.001 | +0.003 / +0.002 | +0.010 | 0.005 | −0.000 | +0.001 | −0.1 ± 0.0 | 0.004 |
| coma +1 | coded ring grid | 157 / 157 / 237 | 1.69 / 3.74 | 1.00 | +0.159 / −0.075 | +0.273 / +0.225 | +0.449 | 0.250 | +0.001 | +0.025 | +5.5 ± 1.3 | 0.243 |
| coma +1 | plain ring grid | 133 / 133 / 237 | 1.72 / 3.45 | 1.00 | +0.368 / −0.079 | +0.472 / +0.225 | +0.465 | 0.292 | +0.001 | +0.113 | +21.1 ± 4.3 | 0.272 |
| coma −1 | coded ring grid | 153 / 153 / 237 | 1.68 / 3.66 | 1.00 | −0.145 / +0.062 | −0.285 / −0.231 | −0.452 | 0.245 | +0.004 | −0.038 | −7.7 ± 1.6 | 0.234 |
| coma −1 | plain ring grid | 123 / 123 / 237 | 1.74 / 3.49 | 1.00 | −0.402 / +0.050 | −0.538 / −0.215 | −0.431 | 0.297 | +0.005 | −0.089 | −17.9 ± 5.3 | 0.279 |
| coma +3 | coded ring grid | 163 / 163 / 237 | 1.51 / 3.34 | 1.00 | +0.682 / −0.104 | +1.219 / +0.736 | +1.145 | 0.796 | +0.003 | +0.126 | +29.0 ± 6.6 | 0.773 |
| coma +3 | plain ring grid | 127 / 127 / 237 | 1.75 / 3.27 | 1.00 | +1.053 / −0.121 | +1.614 / +0.664 | +1.092 | 0.870 | −0.005 | +0.321 | +70.5 ± 18.3 | 0.822 |
| coma −3 | coded ring grid | 141 / 141 / 237 | 1.68 / 3.46 | 1.00 | −0.536 / +0.141 | −0.839 / −0.676 | −1.098 | 0.714 | +0.018 | −0.026 | −10.8 ± 7.4 | 0.709 |
| coma −3 | plain ring grid | 107 / 107 / 237 | 2.03 / 3.43 | 1.00 | −0.880 / +0.147 | −1.552 / −0.600 | −1.047 | 0.817 | −0.008 | +0.341 | +34.3 ± 17.7 | 0.769 |
| astigmatism +2 | coded ring grid | 160 / 160 / 237 | 1.61 / 3.79 | 1.00 | +0.004 / −0.005 | +0.001 / +0.002 | +0.006 | 0.025 | +0.000 | −0.000 | −0.3 ± 0.1 | 0.024 |
| astigmatism +2 | plain ring grid | 144 / 144 / 237 | 1.77 / 3.65 | 1.00 | +0.003 / −0.005 | +0.001 / +0.002 | +0.005 | 0.012 | +0.000 | −0.001 | −0.5 ± 0.1 | 0.009 |
| astigmatism −2 | coded ring grid | 177 / 177 / 237 | 1.42 / 3.68 | 1.00 | +0.005 / −0.006 | +0.003 / +0.002 | +0.006 | 0.023 | +0.001 | −0.002 | −0.2 ± 0.1 | 0.023 |
| astigmatism −2 | plain ring grid | 132 / 132 / 237 | 1.60 / 3.27 | 1.00 | +0.005 / −0.006 | +0.005 / +0.002 | +0.006 | 0.008 | +0.000 | −0.005 | −0.7 ± 0.1 | 0.008 |
| curvature +2 | coded ring grid | 176 / 176 / 237 | 1.43 / 4.38 | 1.00 | +0.002 / −0.005 | +0.001 / +0.001 | +0.004 | 0.031 | +0.005 | −0.002 | −0.5 ± 0.2 | 0.029 |
| curvature +2 | plain ring grid | 153 / 153 / 237 | 1.54 / 4.20 | 1.00 | −0.000 / −0.005 | +0.001 / +0.001 | +0.004 | 0.011 | +0.000 | −0.001 | −0.5 ± 0.1 | 0.008 |
| curvature −2 | coded ring grid | 168 / 168 / 237 | 1.38 / 4.10 | 1.00 | +0.005 / −0.005 | +0.003 / +0.003 | +0.008 | 0.015 | −0.002 | −0.001 | +0.1 ± 0.1 | 0.014 |
| curvature −2 | plain ring grid | 120 / 120 / 237 | 1.56 / 3.31 | 1.00 | +0.005 / −0.005 | +0.004 / +0.003 | +0.009 | 0.011 | +0.000 | −0.004 | −0.6 ± 0.1 | 0.009 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | coded ring grid | 162 / 162 / 237 | 1.92 / 4.34 | 1.00 | +0.302 / −0.019 | +0.734 / +0.245 | +0.672 | 0.329 | +0.001 | +0.223 | +26.9 ± 1.4 | 0.228 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | plain ring grid | 138 / 138 / 237 | 1.95 / 4.11 | 1.00 | +0.624 / −0.006 | +1.087 / +0.240 | +0.708 | 0.436 | −0.003 | +0.371 | +49.1 ± 1.5 | 0.200 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | coded ring grid | 160 / 160 / 237 | 1.89 / 4.29 | 1.00 | −0.143 / −0.003 | −0.246 / −0.128 | −0.442 | 0.120 | +0.006 | −0.056 | −6.1 ± 0.8 | 0.110 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | plain ring grid | 122 / 122 / 237 | 2.27 / 4.32 | 1.00 | −0.295 / −0.002 | −0.361 / −0.116 | −0.408 | 0.141 | +0.002 | −0.110 | −13.6 ± 1.1 | 0.108 |
| two terms: walk −6 mm + coma −1 | coded ring grid | 162 / 162 / 237 | 1.55 / 3.74 | 1.00 | −0.154 / +0.069 | −0.296 / −0.253 | −0.467 | 0.269 | +0.004 | −0.028 | −6.8 ± 1.7 | 0.261 |
| two terms: walk −6 mm + coma −1 | plain ring grid | 124 / 124 / 237 | 1.75 / 3.48 | 1.00 | −0.357 / +0.047 | −0.488 / −0.230 | −0.429 | 0.288 | +0.001 | +0.113 | +9.3 ± 6.0 | 0.274 |
| coma −1 + curvature +1 | coded ring grid | 151 / 151 / 237 | 1.70 / 3.80 | 1.00 | −0.278 / +0.018 | −0.437 / −0.237 | −0.482 | 0.250 | +0.005 | −0.148 | −19.9 ± 1.7 | 0.207 |
| coma −1 + curvature +1 | plain ring grid | 123 / 123 / 237 | 1.84 / 3.57 | 1.00 | −0.645 / +0.020 | −1.022 / −0.218 | −0.460 | 0.289 | +0.006 | −0.417 | −55.8 ± 2.1 | 0.141 |
| black clipped at 0.06 (ideal lens) | coded ring grid | 151 / 151 / 237 | 1.60 / 3.67 | 1.00 | +0.005 / −0.005 | +0.003 / +0.002 | +0.006 | 0.026 | +0.001 | −0.001 | −0.1 ± 0.2 | 0.026 |
| black clipped at 0.06 (ideal lens) | plain ring grid | 122 / 122 / 237 | 1.66 / 3.49 | 1.00 | +0.005 / −0.005 | +0.004 / +0.002 | +0.006 | 0.006 | +0.000 | +0.003 | +0.2 ± 0.1 | 0.005 |
| black clipped at 0.06 (ideal lens) | chessboard | 892 / 913 / 962 | 1.38 / 3.75 | 1.00 | +0.005 / −0.005 | +0.002 / +0.002 | +0.006 | 0.032 | +0.000 | +0.004 | +0.0 ± 0.1 | 0.031 |
| black clipped at 0.15 (ideal lens) | coded ring grid | 94 / 94 / 237 | 2.06 / 3.74 | 1.00 | +0.005 / −0.005 | +0.002 / +0.003 | +0.008 | 0.054 | −0.005 | −0.006 | −0.3 ± 0.6 | 0.052 |
| black clipped at 0.15 (ideal lens) | plain ring grid | 116 / 116 / 237 | 1.54 / 3.39 | 1.00 | +0.005 / −0.005 | +0.005 / +0.002 | +0.007 | 0.017 | +0.000 | −0.001 | −0.3 ± 0.4 | 0.017 |
| black clipped at 0.15 (ideal lens) | chessboard | 899 / 913 / 962 | 1.36 / 3.72 | 1.00 | +0.005 / −0.005 | +0.002 / +0.002 | +0.006 | 0.048 | +0.000 | +0.004 | −0.1 ± 0.1 | 0.047 |
| gamma 0.7 (ideal lens) | coded ring grid | 133 / 133 / 237 | 1.73 / 3.70 | 1.00 | +0.005 / −0.005 | +0.003 / +0.002 | +0.007 | 0.034 | +0.004 | +0.004 | −0.2 ± 0.2 | 0.031 |
| gamma 0.7 (ideal lens) | plain ring grid | 118 / 118 / 237 | 1.72 / 3.21 | 1.00 | +0.005 / −0.005 | +0.004 / +0.002 | +0.007 | 0.018 | +0.000 | −0.011 | −1.2 ± 0.3 | 0.017 |
| gamma 0.7 (ideal lens) | chessboard | 822 / 913 / 962 | 1.51 / 3.82 | 1.00 | +0.005 / −0.005 | +0.002 / +0.002 | +0.006 | 0.037 | +0.001 | +0.004 | +0.0 ± 0.1 | 0.037 |
| black clipped at 0.15 (walk −6 mm) | coded ring grid | 96 / 96 / 237 | 2.06 / 3.67 | 1.00 | +0.005 / −0.005 | +0.002 / +0.003 | +0.008 | 0.054 | −0.004 | −0.016 | −1.3 ± 0.6 | 0.051 |
| black clipped at 0.15 (walk −6 mm) | plain ring grid | 118 / 118 / 237 | 1.52 / 3.37 | 1.00 | +0.005 / −0.005 | +0.004 / +0.002 | +0.006 | 0.017 | +0.000 | −0.009 | −1.0 ± 0.4 | 0.017 |

### Tilted ring camera: what a calibration would report (fits 2 and 3)

| Lens | Target | Central camera: residual, px rms | Top, v: near / far, px | Bottom, v: near / far, px | Sides, inward: near / far, px | c_u | c_v | κ | Left, px | With a walk: e, mm | c_u | c_v | κ | Left, px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ideal | coded ring grid | 0.024 | +0.000 / +0.007 | −0.001 / +0.003 | +0.002 / −0.002 | +0.005 | −0.001 | −0.2 ± 0.5 | 0.023 | −0.16 ± 0.12 | +0.006 | −0.001 | −0.2 ± 0.5 | 0.023 |
| ideal | plain ring grid | 0.004 | NaN / +0.000 | NaN / +0.000 | NaN / −0.001 | +0.000 | −0.003 | −0.7 ± 0.2 | 0.004 | −0.05 ± 0.03 | +0.000 | −0.003 | −0.7 ± 0.2 | 0.004 |
| ideal | chessboard | 0.031 | −0.007 / +0.003 | +0.005 / +0.002 | +0.004 / −0.003 | +0.000 | +0.006 | +0.1 ± 0.3 | 0.031 | −0.08 ± 0.05 | +0.000 | +0.006 | +0.1 ± 0.3 | 0.031 |
| walk −6 mm | coded ring grid | 0.070 | −0.011 / +0.026 | −0.011 / +0.005 | +0.061 / −0.018 | +0.001 | +0.005 | −2.5 ± 1.4 | 0.068 | −6.08 ± 0.12 | +0.006 | −0.003 | +0.0 ± 0.5 | 0.023 |
| walk −6 mm | plain ring grid | 0.049 | NaN / +0.009 | NaN / +0.012 | NaN / −0.004 | +0.003 | −0.015 | −3.2 ± 2.1 | 0.049 | −5.93 ± 0.04 | +0.000 | −0.012 | −1.5 ± 0.2 | 0.005 |
| vignette 1.0 / +0.5 | coded ring grid | 0.019 | +0.004 / +0.002 | −0.006 / +0.004 | −0.000 / +0.003 | −0.000 | −0.006 | −0.1 ± 0.4 | 0.019 | −0.43 ± 0.09 | −0.000 | −0.007 | +0.1 ± 0.4 | 0.018 |
| vignette 1.0 / +0.5 | plain ring grid | 0.010 | NaN / −0.000 | NaN / +0.003 | NaN / +0.002 | −0.001 | −0.008 | −0.9 ± 0.4 | 0.009 | −0.35 ± 0.07 | −0.001 | −0.007 | −0.7 ± 0.4 | 0.009 |
| vignette 1.0 / +1.0 | coded ring grid | 0.021 | +0.002 / +0.006 | −0.001 / +0.003 | +0.006 / −0.004 | +0.001 | +0.000 | −0.5 ± 0.5 | 0.021 | −0.40 ± 0.10 | +0.002 | −0.001 | −0.3 ± 0.5 | 0.020 |
| vignette 1.0 / +1.0 | plain ring grid | 0.010 | NaN / +0.002 | NaN / +0.001 | NaN / −0.001 | −0.001 | −0.001 | −0.4 ± 0.5 | 0.010 | −0.40 ± 0.07 | −0.000 | −0.002 | −0.4 ± 0.5 | 0.010 |
| vignette 1.0 / +1.5 | coded ring grid | 0.024 | +0.000 / −0.001 | −0.002 / +0.002 | −0.004 / +0.005 | +0.002 | −0.003 | +0.2 ± 0.8 | 0.024 | +0.45 ± 0.12 | +0.001 | +0.001 | +0.5 ± 0.8 | 0.024 |
| vignette 1.0 / +1.5 | plain ring grid | 0.014 | NaN / −0.004 | NaN / −0.001 | NaN / +0.005 | −0.001 | −0.004 | +0.3 ± 0.7 | 0.013 | +0.43 ± 0.09 | −0.001 | −0.001 | +0.4 ± 0.6 | 0.013 |
| vignette 1.0 / −1.5 | coded ring grid | 0.023 | −0.000 / +0.006 | −0.000 / +0.004 | +0.007 / −0.002 | +0.000 | −0.003 | −0.3 ± 0.6 | 0.022 | −0.29 ± 0.11 | +0.001 | −0.004 | −0.2 ± 0.6 | 0.022 |
| vignette 1.0 / −1.5 | plain ring grid | 0.014 | +0.001 / +0.004 | −0.001 / +0.004 | −0.000 / −0.004 | +0.000 | −0.003 | −1.2 ± 0.6 | 0.014 | −0.46 ± 0.08 | +0.001 | −0.005 | −1.2 ± 0.6 | 0.013 |
| vignette 1.2 / +1.5 | coded ring grid | 0.062 | −0.006 / +0.020 | −0.001 / +0.007 | +0.052 / −0.017 | +0.003 | +0.012 | −1.1 ± 1.3 | 0.061 | −5.08 ± 0.11 | +0.003 | −0.003 | +0.5 ± 0.5 | 0.022 |
| vignette 1.2 / +1.5 | plain ring grid | 0.042 | NaN / +0.009 | NaN / +0.008 | NaN / −0.004 | −0.005 | +0.015 | +0.3 ± 1.8 | 0.042 | −4.84 ± 0.10 | +0.001 | −0.006 | −0.1 ± 0.6 | 0.013 |
| spherical +0.5 | coded ring grid | 0.019 | −0.002 / +0.009 | −0.002 / +0.004 | +0.001 / −0.002 | −0.001 | +0.001 | +0.1 ± 0.5 | 0.019 | −0.46 ± 0.11 | −0.000 | −0.000 | +0.1 ± 0.5 | 0.019 |
| spherical +0.5 | plain ring grid | 0.004 | NaN / +0.001 | NaN / +0.003 | NaN / +0.000 | +0.000 | −0.001 | −0.4 ± 0.3 | 0.004 | +0.07 ± 0.04 | +0.000 | −0.001 | −0.4 ± 0.3 | 0.004 |
| spherical −0.5 | coded ring grid | 0.020 | +0.001 / +0.003 | +0.001 / +0.001 | +0.000 / +0.000 | +0.003 | +0.001 | −0.1 ± 0.4 | 0.020 | +0.08 ± 0.09 | +0.003 | +0.001 | −0.1 ± 0.4 | 0.020 |
| spherical −0.5 | plain ring grid | 0.005 | NaN / −0.001 | NaN / −0.000 | NaN / +0.000 | −0.000 | −0.005 | −0.6 ± 0.2 | 0.005 | −0.03 ± 0.03 | −0.000 | −0.005 | −0.6 ± 0.2 | 0.005 |
| spherical +1.5 | coded ring grid | 0.018 | −0.005 / +0.008 | −0.000 / −0.001 | +0.000 / −0.007 | +0.005 | −0.002 | −0.5 ± 0.6 | 0.018 | −0.32 ± 0.11 | +0.005 | −0.003 | −0.5 ± 0.6 | 0.017 |
| spherical +1.5 | plain ring grid | 0.005 | NaN / +0.003 | NaN / −0.002 | NaN / −0.001 | +0.000 | +0.002 | −0.4 ± 0.2 | 0.005 | −0.02 ± 0.04 | +0.000 | +0.002 | −0.4 ± 0.2 | 0.005 |
| spherical −1.5 | coded ring grid | 0.006 | +0.002 / −0.002 | −0.001 / +0.002 | −0.002 / +0.002 | −0.001 | −0.004 | +0.6 ± 0.2 | 0.006 | −0.03 ± 0.03 | −0.001 | −0.004 | +0.6 ± 0.2 | 0.006 |
| spherical −1.5 | plain ring grid | 0.004 | NaN / +0.000 | NaN / +0.000 | NaN / −0.000 | −0.000 | +0.002 | −0.2 ± 0.1 | 0.004 | −0.01 ± 0.02 | −0.000 | +0.001 | −0.2 ± 0.1 | 0.004 |
| coma +1 | coded ring grid | 0.072 | −0.035 / +0.014 | −0.032 / +0.030 | +0.020 / +0.010 | +0.004 | −0.007 | +2.7 ± 1.7 | 0.072 | −0.22 ± 0.36 | +0.004 | −0.008 | +2.6 ± 1.7 | 0.072 |
| coma +1 | plain ring grid | 0.032 | +0.003 / +0.007 | −0.053 / +0.024 | +0.016 / +0.001 | +0.002 | −0.038 | −2.4 ± 1.2 | 0.030 | −0.52 ± 0.21 | +0.002 | −0.040 | −2.6 ± 1.1 | 0.030 |
| coma −1 | coded ring grid | 0.055 | +0.026 / +0.001 | +0.023 / −0.021 | −0.010 / −0.016 | +0.008 | +0.009 | −2.8 ± 1.2 | 0.052 | +0.45 ± 0.31 | +0.008 | +0.010 | −2.9 ± 1.2 | 0.052 |
| coma −1 | plain ring grid | 0.024 | NaN / −0.005 | NaN / −0.010 | NaN / −0.000 | −0.002 | +0.013 | +0.3 ± 1.1 | 0.023 | −0.02 ± 0.18 | −0.002 | +0.013 | +0.4 ± 1.1 | 0.023 |
| coma +3 | coded ring grid | 0.191 | −0.072 / +0.036 | −0.083 / +0.058 | −0.065 / +0.019 | −0.016 | −0.019 | +16.8 ± 4.4 | 0.183 | −2.60 ± 1.02 | −0.017 | −0.033 | +17.8 ± 4.3 | 0.181 |
| coma +3 | plain ring grid | 0.101 | NaN / +0.014 | NaN / +0.049 | NaN / −0.011 | +0.005 | −0.031 | +2.7 ± 4.7 | 0.100 | +1.01 ± 0.72 | +0.004 | −0.029 | +2.0 ± 4.7 | 0.100 |
| coma −3 | coded ring grid | 0.191 | +0.128 / −0.023 | +0.018 / −0.075 | +0.012 / −0.013 | +0.016 | +0.053 | −6.4 ± 4.7 | 0.185 | −0.48 ± 1.11 | +0.016 | +0.050 | −6.3 ± 4.7 | 0.185 |
| coma −3 | plain ring grid | 0.108 | NaN / −0.003 | NaN / −0.039 | NaN / +0.005 | −0.004 | +0.015 | −4.9 ± 5.5 | 0.107 | −1.08 ± 0.84 | −0.004 | +0.008 | −5.0 ± 5.5 | 0.106 |
| astigmatism +2 | coded ring grid | 0.022 | +0.001 / +0.009 | −0.003 / +0.001 | −0.000 / −0.002 | +0.004 | −0.000 | −0.1 ± 0.5 | 0.022 | −0.17 ± 0.12 | +0.004 | −0.001 | −0.1 ± 0.5 | 0.022 |
| astigmatism +2 | plain ring grid | 0.007 | +0.002 / +0.000 | −0.003 / +0.004 | −0.004 / +0.000 | −0.000 | −0.003 | −0.7 ± 0.2 | 0.007 | +0.11 ± 0.05 | −0.000 | −0.003 | −0.7 ± 0.2 | 0.007 |
| astigmatism −2 | coded ring grid | 0.021 | −0.000 / +0.004 | +0.000 / +0.003 | +0.000 / +0.000 | −0.000 | −0.000 | +0.1 ± 0.3 | 0.021 | +0.13 ± 0.10 | −0.000 | −0.000 | −0.0 ± 0.3 | 0.021 |
| astigmatism −2 | plain ring grid | 0.006 | NaN / −0.000 | NaN / −0.002 | NaN / +0.001 | +0.000 | −0.006 | −0.6 ± 0.2 | 0.006 | −0.12 ± 0.04 | +0.000 | −0.006 | −0.6 ± 0.2 | 0.006 |
| curvature +2 | coded ring grid | 0.027 | −0.001 / +0.009 | −0.004 / +0.000 | −0.002 / −0.000 | +0.011 | +0.003 | +0.4 ± 0.5 | 0.026 | −0.21 ± 0.14 | +0.011 | +0.003 | +0.5 ± 0.5 | 0.026 |
| curvature +2 | plain ring grid | 0.007 | +0.002 / +0.001 | −0.004 / +0.001 | −0.002 / −0.001 | +0.000 | +0.002 | −0.3 ± 0.2 | 0.007 | +0.12 ± 0.05 | +0.000 | +0.002 | −0.2 ± 0.2 | 0.007 |
| curvature −2 | coded ring grid | 0.014 | −0.000 / +0.002 | +0.003 / −0.000 | +0.001 / +0.002 | −0.002 | +0.001 | +0.1 ± 0.2 | 0.014 | +0.03 ± 0.07 | −0.002 | +0.001 | +0.1 ± 0.2 | 0.014 |
| curvature −2 | plain ring grid | 0.008 | NaN / −0.000 | NaN / −0.007 | NaN / −0.000 | −0.001 | −0.004 | −0.5 ± 0.2 | 0.008 | −0.12 ± 0.06 | −0.001 | −0.005 | −0.5 ± 0.2 | 0.008 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | coded ring grid | 0.104 | −0.007 / +0.026 | −0.046 / +0.008 | −0.035 / +0.006 | −0.007 | −0.025 | +1.3 ± 2.6 | 0.102 | −3.57 ± 0.70 | −0.004 | −0.024 | +1.5 ± 2.5 | 0.098 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | plain ring grid | 0.051 | −0.018 / +0.030 | −0.051 / +0.010 | +0.034 / −0.005 | +0.001 | +0.007 | +4.8 ± 1.8 | 0.050 | −4.93 ± 0.31 | +0.002 | +0.025 | +4.3 ± 1.3 | 0.036 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | coded ring grid | 0.070 | −0.021 / +0.025 | +0.017 / +0.005 | +0.112 / −0.022 | +0.014 | +0.015 | −1.4 ± 1.6 | 0.067 | −5.68 ± 0.31 | +0.015 | +0.020 | −0.1 ± 1.1 | 0.045 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | plain ring grid | 0.054 | NaN / +0.009 | NaN / +0.006 | NaN / −0.003 | +0.001 | −0.040 | −5.6 ± 1.8 | 0.052 | −6.38 ± 0.19 | +0.003 | −0.008 | −1.8 ± 0.8 | 0.022 |
| two terms: walk −6 mm + coma −1 | coded ring grid | 0.079 | +0.012 / +0.016 | +0.021 / −0.011 | +0.082 / −0.034 | +0.007 | +0.014 | −6.2 ± 1.4 | 0.074 | −5.10 ± 0.29 | +0.007 | +0.006 | −3.9 ± 1.0 | 0.051 |
| two terms: walk −6 mm + coma −1 | plain ring grid | 0.051 | NaN / +0.004 | NaN / +0.003 | NaN / −0.003 | +0.002 | +0.039 | +3.1 ± 2.4 | 0.051 | −5.65 ± 0.22 | −0.000 | +0.034 | +3.5 ± 1.2 | 0.026 |
| coma −1 + curvature +1 | coded ring grid | 0.061 | +0.009 / +0.008 | +0.047 / −0.015 | +0.092 / −0.017 | +0.012 | +0.026 | +0.8 ± 1.6 | 0.059 | −0.83 ± 0.39 | +0.011 | +0.025 | +0.7 ± 1.6 | 0.058 |
| coma −1 + curvature +1 | plain ring grid | 0.020 | NaN / −0.006 | NaN / −0.006 | NaN / +0.002 | +0.001 | −0.007 | −2.0 ± 0.9 | 0.020 | +0.23 ± 0.17 | +0.001 | −0.008 | −2.2 ± 1.0 | 0.020 |
| black clipped at 0.06 (ideal lens) | coded ring grid | 0.025 | +0.001 / +0.007 | −0.002 / +0.004 | +0.002 / −0.001 | +0.006 | −0.000 | −0.1 ± 0.5 | 0.024 | −0.11 ± 0.13 | +0.006 | −0.001 | −0.0 ± 0.6 | 0.024 |
| black clipped at 0.06 (ideal lens) | plain ring grid | 0.005 | NaN / +0.001 | NaN / +0.001 | NaN / −0.000 | +0.001 | +0.003 | +0.1 ± 0.2 | 0.005 | −0.02 ± 0.04 | +0.001 | +0.003 | +0.1 ± 0.2 | 0.005 |
| black clipped at 0.06 (ideal lens) | chessboard | 0.031 | −0.007 / +0.003 | +0.005 / +0.003 | +0.004 / −0.003 | +0.000 | +0.006 | +0.1 ± 0.3 | 0.031 | −0.08 ± 0.05 | +0.000 | +0.005 | +0.1 ± 0.3 | 0.031 |
| black clipped at 0.15 (ideal lens) | coded ring grid | 0.046 | −0.010 / +0.007 | +0.001 / NaN | −0.008 / −0.004 | +0.008 | +0.001 | −0.8 ± 2.4 | 0.045 | +0.04 ± 0.45 | +0.008 | +0.001 | −0.7 ± 2.5 | 0.045 |
| black clipped at 0.15 (ideal lens) | plain ring grid | 0.015 | NaN / +0.001 | NaN / −0.008 | NaN / −0.002 | −0.001 | +0.058 | +5.4 ± 0.6 | 0.011 | +0.40 ± 0.11 | −0.001 | +0.062 | +5.7 ± 0.6 | 0.011 |
| black clipped at 0.15 (ideal lens) | chessboard | 0.047 | −0.002 / +0.003 | +0.005 / +0.004 | +0.003 / −0.004 | −0.001 | +0.005 | −0.8 ± 0.5 | 0.047 | −0.12 ± 0.08 | −0.001 | +0.004 | −0.8 ± 0.5 | 0.047 |
| gamma 0.7 (ideal lens) | coded ring grid | 0.030 | −0.005 / +0.005 | +0.004 / −0.002 | +0.004 / −0.002 | +0.004 | +0.006 | −0.1 ± 0.8 | 0.030 | −0.51 ± 0.18 | +0.004 | +0.004 | +0.2 ± 0.7 | 0.030 |
| gamma 0.7 (ideal lens) | plain ring grid | 0.017 | NaN / +0.002 | NaN / +0.015 | NaN / −0.000 | +0.000 | −0.026 | −3.8 ± 0.7 | 0.015 | +0.01 ± 0.14 | +0.000 | −0.026 | −3.8 ± 0.7 | 0.015 |
| gamma 0.7 (ideal lens) | chessboard | 0.036 | −0.007 / +0.003 | +0.005 / +0.003 | +0.004 / −0.003 | +0.000 | +0.005 | +0.1 ± 0.4 | 0.036 | −0.05 ± 0.06 | +0.000 | +0.005 | +0.1 ± 0.4 | 0.036 |
| black clipped at 0.15 (walk −6 mm) | coded ring grid | 0.069 | −0.045 / +0.020 | +0.013 / NaN | +0.117 / −0.016 | +0.008 | +0.047 | +1.0 ± 3.7 | 0.064 | −5.83 ± 0.43 | +0.010 | +0.013 | +0.5 ± 2.6 | 0.044 |
| black clipped at 0.15 (walk −6 mm) | plain ring grid | 0.039 | NaN / +0.009 | NaN / −0.004 | NaN / −0.005 | +0.003 | +0.051 | +2.9 ± 2.1 | 0.037 | −6.04 ± 0.14 | −0.001 | +0.042 | +3.2 ± 0.7 | 0.012 |

### Untilted camera: the spot, and the detector against the truth (fit 1)

| Lens | Target | With σ / found / in frame | σ median / largest, px | Pupil passed | Centroid/σ along v, near / far | Centroid/σ radial, near / far | Radial skew | Bias, px rms | c_u | c_v | κ | Left, px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ideal | coded ring grid | 173 / 173 / 201 | 1.07 / 2.63 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.004 | −0.001 | +0.001 | −0.3 ± 0.1 | 0.003 |
| ideal | plain ring grid | 163 / 163 / 201 | 1.01 / 1.86 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.003 | +0.000 | +0.000 | −0.6 ± 0.1 | 0.003 |
| ideal | chessboard | 772 / 779 / 814 | 1.07 / 2.73 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.018 | +0.002 | −0.001 | +1.0 ± 0.3 | 0.017 |
| walk −6 mm | coded ring grid | 174 / 174 / 201 | 1.07 / 2.63 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | +0.000 | 0.013 | −0.000 | +0.001 | −0.5 ± 0.4 | 0.013 |
| walk −6 mm | plain ring grid | 162 / 162 / 201 | 1.02 / 1.87 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | +0.000 | 0.009 | +0.001 | +0.000 | −1.0 ± 0.4 | 0.009 |
| vignette 1.0 / +0.5 | coded ring grid | 173 / 173 / 201 | 1.02 / 2.56 | 0.94 | −0.013 / +0.003 | −0.095 / +0.092 | −0.002 | 0.100 | −0.004 | +0.005 | +6.3 ± 3.7 | 0.099 |
| vignette 1.0 / +0.5 | plain ring grid | 165 / 165 / 201 | 0.98 / 1.79 | 0.94 | −0.012 / +0.001 | −0.093 / +0.093 | −0.002 | 0.094 | −0.004 | +0.001 | +5.3 ± 4.9 | 0.094 |
| vignette 1.0 / +1.0 | coded ring grid | 171 / 171 / 201 | 0.99 / 2.47 | 0.88 | −0.030 / +0.003 | −0.215 / +0.205 | −0.002 | 0.210 | −0.009 | +0.006 | +6.6 ± 8.3 | 0.209 |
| vignette 1.0 / +1.0 | plain ring grid | 161 / 161 / 201 | 0.98 / 1.69 | 0.88 | −0.030 / +0.004 | −0.213 / +0.207 | −0.002 | 0.202 | −0.027 | +0.008 | −18.2 ± 11.2 | 0.200 |
| vignette 1.0 / +1.5 | coded ring grid | 171 / 171 / 201 | 0.96 / 2.39 | 0.82 | −0.046 / +0.002 | −0.341 / +0.322 | −0.003 | 0.314 | −0.018 | +0.007 | +0.7 ± 12.5 | 0.314 |
| spherical +0.5 | coded ring grid | 169 / 169 / 201 | 1.42 / 2.37 | 1.00 | +0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.005 | −0.001 | +0.001 | +0.4 ± 0.1 | 0.005 |
| spherical +0.5 | plain ring grid | 164 / 164 / 201 | 1.39 / 2.31 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.002 | +0.000 | +0.000 | −0.4 ± 0.1 | 0.002 |
| spherical −0.5 | coded ring grid | 158 / 158 / 201 | 0.76 / 3.10 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.003 | −0.000 | +0.000 | −0.2 ± 0.1 | 0.003 |
| spherical −0.5 | plain ring grid | 144 / 144 / 201 | 0.75 / 2.27 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.004 | −0.000 | +0.000 | −1.1 ± 0.2 | 0.003 |
| spherical +1.5 | coded ring grid | 159 / 159 / 201 | 2.28 / 3.14 | 1.00 | +0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.012 | +0.001 | +0.000 | +0.1 ± 0.3 | 0.012 |
| spherical +1.5 | plain ring grid | 149 / 149 / 201 | 2.27 / 3.08 | 1.00 | +0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.004 | −0.000 | −0.000 | +0.3 ± 0.1 | 0.004 |
| coma −1 | coded ring grid | 128 / 128 / 201 | 1.21 / 2.64 | 1.00 | −0.040 / −0.028 | −0.237 / −0.380 | −0.660 | 0.282 | +0.013 | −0.009 | −19.8 ± 11.3 | 0.279 |
| coma −1 | plain ring grid | 125 / 125 / 201 | 1.20 / 1.87 | 1.00 | −0.061 / +0.005 | −0.364 / −0.353 | −0.659 | 0.318 | −0.009 | +0.019 | −90.1 ± 16.6 | 0.298 |
| coma +3 | coded ring grid | 135 / 135 / 201 | 1.19 / 2.61 | 1.00 | −0.054 / −0.016 | +1.074 / +1.017 | +1.379 | 0.916 | +0.053 | −0.054 | +431.1 ± 34.9 | 0.731 |
| coma +3 | plain ring grid | 98 / 98 / 201 | 1.28 / 1.71 | 1.00 | −0.191 / +0.012 | +1.580 / +1.017 | +1.369 | 1.045 | +0.087 | −0.036 | +419.0 ± 44.6 | 0.862 |
| astigmatism +2 | coded ring grid | 150 / 150 / 201 | 1.32 / 2.77 | 1.00 | −0.000 / +0.000 | −0.000 / −0.000 | −0.000 | 0.014 | +0.001 | +0.001 | −1.0 ± 0.2 | 0.013 |
| astigmatism +2 | plain ring grid | 153 / 153 / 201 | 1.25 / 2.65 | 1.00 | −0.000 / +0.000 | −0.000 / −0.000 | −0.000 | 0.006 | −0.001 | +0.000 | −1.2 ± 0.1 | 0.005 |
| curvature +2 | coded ring grid | 162 / 162 / 201 | 1.44 / 3.66 | 1.00 | −0.000 / +0.000 | −0.000 / +0.000 | −0.000 | 0.014 | +0.001 | +0.002 | −0.1 ± 0.1 | 0.014 |
| curvature +2 | plain ring grid | 158 / 158 / 201 | 1.44 / 3.35 | 1.00 | −0.000 / +0.000 | −0.000 / −0.000 | −0.000 | 0.006 | −0.000 | +0.000 | −0.7 ± 0.0 | 0.004 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | coded ring grid | 146 / 146 / 201 | 1.82 / 3.55 | 1.00 | +0.042 / −0.000 | +0.844 / +0.301 | +0.684 | 0.367 | +0.011 | −0.007 | +30.5 ± 2.1 | 0.278 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | plain ring grid | 141 / 141 / 201 | 1.98 / 3.69 | 1.00 | −0.061 / +0.010 | +0.991 / +0.284 | +0.674 | 0.448 | +0.026 | −0.009 | +43.3 ± 1.7 | 0.245 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | coded ring grid | 151 / 151 / 201 | 1.73 / 3.35 | 1.00 | −0.023 / −0.002 | −0.318 / −0.140 | −0.513 | 0.129 | −0.006 | +0.001 | −0.4 ± 1.4 | 0.129 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | plain ring grid | 139 / 139 / 201 | 1.82 / 3.19 | 1.00 | +0.055 / +0.003 | −0.364 / −0.139 | −0.540 | 0.153 | −0.009 | +0.001 | −15.7 ± 1.5 | 0.129 |
| two terms: walk −6 mm + coma −1 | coded ring grid | 125 / 125 / 201 | 1.17 / 2.69 | 1.00 | −0.020 / −0.023 | −0.272 / −0.360 | −0.598 | 0.309 | +0.034 | +0.001 | +21.6 ± 11.7 | 0.305 |
| two terms: walk −6 mm + coma −1 | plain ring grid | 120 / 120 / 201 | 1.15 / 2.05 | 1.00 | −0.061 / −0.015 | −0.310 / −0.349 | −0.602 | 0.343 | +0.095 | −0.025 | +97.1 ± 19.1 | 0.319 |
| coma −1 + curvature +1 | coded ring grid | 137 / 137 / 201 | 1.39 / 2.52 | 1.00 | −0.052 / +0.022 | −0.287 / −0.301 | −0.569 | 0.254 | −0.023 | +0.003 | −35.7 ± 3.7 | 0.219 |
| coma −1 + curvature +1 | plain ring grid | 132 / 132 / 201 | 1.37 / 2.52 | 1.00 | −0.064 / +0.009 | −0.339 / −0.307 | −0.588 | 0.312 | −0.031 | +0.019 | −63.2 ± 3.6 | 0.211 |
| black clipped at 0.06 (ideal lens) | chessboard | 772 / 779 / 814 | 1.09 / 2.79 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.018 | +0.002 | −0.001 | +1.0 ± 0.3 | 0.018 |
| black clipped at 0.15 (ideal lens) | coded ring grid | 34 / 34 / 201 | 1.50 / 1.88 | 1.00 | +0.000 / +0.000 | NaN / −0.000 | −0.000 | 0.020 | −0.003 | +0.003 | −0.7 ± 3.2 | 0.019 |
| black clipped at 0.15 (ideal lens) | plain ring grid | 121 / 121 / 201 | 0.97 / 1.59 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.006 | +0.002 | +0.000 | +2.6 ± 0.4 | 0.006 |
| black clipped at 0.15 (ideal lens) | chessboard | 768 / 780 / 814 | 1.08 / 2.78 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.034 | +0.001 | −0.001 | +0.9 ± 0.6 | 0.034 |
| gamma 0.7 (ideal lens) | chessboard | 730 / 781 / 814 | 1.16 / 2.89 | 1.00 | −0.000 / −0.000 | −0.000 / −0.000 | −0.000 | 0.018 | +0.002 | −0.001 | +0.9 ± 0.3 | 0.018 |

### Untilted camera: what a calibration would report (fits 2 and 3)

| Lens | Target | Central camera: residual, px rms | Top, v: near / far, px | Bottom, v: near / far, px | Sides, inward: near / far, px | c_u | c_v | κ | Left, px | With a walk: e, mm | c_u | c_v | κ | Left, px |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| ideal | coded ring grid | 0.003 | −0.000 / +0.000 | −0.000 / +0.001 | −0.000 / +0.000 | −0.000 | +0.001 | −0.2 ± 0.1 | 0.003 | −0.03 ± 0.07 | −0.000 | +0.001 | −0.3 ± 0.1 | 0.003 |
| ideal | plain ring grid | 0.003 | −0.000 / +0.000 | −0.000 / −0.000 | −0.000 / −0.000 | +0.000 | −0.000 | −0.7 ± 0.2 | 0.003 | −0.07 ± 0.06 | +0.000 | −0.000 | −0.8 ± 0.2 | 0.003 |
| ideal | chessboard | 0.017 | −0.004 / −0.001 | −0.002 / +0.003 | +0.004 / −0.001 | +0.003 | −0.000 | +1.0 ± 0.3 | 0.017 | −0.03 ± 0.12 | +0.004 | −0.000 | +1.0 ± 0.3 | 0.017 |
| walk −6 mm | coded ring grid | 0.015 | −0.002 / +0.001 | +0.001 / +0.002 | +0.004 / −0.003 | −0.005 | +0.002 | +2.3 ± 0.6 | 0.015 | −5.31 ± 0.08 | −0.001 | +0.000 | −0.7 ± 0.2 | 0.004 |
| walk −6 mm | plain ring grid | 0.015 | −0.001 / −0.001 | +0.006 / +0.000 | +0.003 / −0.003 | −0.005 | −0.001 | +1.5 ± 0.9 | 0.015 | −5.52 ± 0.06 | +0.001 | −0.000 | −1.3 ± 0.2 | 0.003 |
| vignette 1.0 / +0.5 | coded ring grid | 0.006 | −0.001 / −0.002 | −0.001 / +0.003 | +0.001 / +0.002 | +0.001 | +0.001 | +0.3 ± 0.3 | 0.006 | −0.41 ± 0.13 | +0.001 | +0.001 | +0.1 ± 0.3 | 0.006 |
| vignette 1.0 / +0.5 | plain ring grid | 0.005 | −0.002 / −0.002 | +0.001 / +0.002 | +0.001 / +0.001 | +0.000 | +0.000 | −0.6 ± 0.3 | 0.005 | −0.37 ± 0.11 | +0.000 | +0.000 | −0.8 ± 0.3 | 0.005 |
| vignette 1.0 / +1.0 | coded ring grid | 0.007 | +0.003 / +0.001 | +0.000 / −0.000 | −0.000 / −0.001 | −0.001 | +0.002 | −0.1 ± 0.3 | 0.007 | −0.83 ± 0.15 | −0.001 | +0.001 | −0.5 ± 0.3 | 0.007 |
| vignette 1.0 / +1.0 | plain ring grid | 0.007 | +0.001 / +0.002 | −0.001 / −0.001 | +0.001 / −0.000 | −0.001 | −0.000 | −0.2 ± 0.5 | 0.007 | −0.76 ± 0.14 | −0.000 | +0.000 | −0.7 ± 0.5 | 0.006 |
| vignette 1.0 / +1.5 | coded ring grid | 0.008 | −0.001 / −0.001 | +0.001 / +0.004 | −0.000 / +0.002 | −0.001 | +0.002 | +0.5 ± 0.4 | 0.008 | −0.39 ± 0.17 | −0.000 | +0.002 | +0.3 ± 0.4 | 0.008 |
| spherical +0.5 | coded ring grid | 0.005 | −0.001 / +0.001 | +0.000 / +0.002 | +0.001 / +0.001 | −0.001 | +0.001 | +0.3 ± 0.2 | 0.004 | −0.14 ± 0.09 | −0.001 | +0.002 | +0.3 ± 0.2 | 0.004 |
| spherical +0.5 | plain ring grid | 0.002 | −0.000 / +0.000 | +0.001 / +0.000 | +0.000 / +0.000 | −0.000 | +0.000 | −0.5 ± 0.1 | 0.002 | +0.09 ± 0.04 | −0.000 | +0.000 | −0.5 ± 0.1 | 0.002 |
| spherical −0.5 | coded ring grid | 0.003 | −0.001 / −0.000 | −0.001 / +0.001 | −0.001 / +0.001 | −0.000 | −0.000 | −0.4 ± 0.1 | 0.003 | −0.12 ± 0.07 | +0.000 | −0.000 | −0.4 ± 0.1 | 0.003 |
| spherical −0.5 | plain ring grid | 0.003 | −0.001 / +0.000 | −0.001 / −0.000 | −0.001 / −0.000 | +0.001 | −0.000 | −0.7 ± 0.3 | 0.003 | −0.25 ± 0.07 | +0.001 | −0.000 | −0.9 ± 0.3 | 0.003 |
| spherical +1.5 | coded ring grid | 0.011 | −0.000 / +0.003 | +0.000 / −0.001 | +0.000 / −0.000 | +0.001 | −0.001 | +0.7 ± 0.3 | 0.011 | +0.98 ± 0.25 | +0.001 | −0.001 | +0.8 ± 0.3 | 0.010 |
| spherical +1.5 | plain ring grid | 0.004 | −0.000 / +0.000 | +0.001 / −0.001 | +0.000 / −0.001 | −0.001 | +0.000 | +0.2 ± 0.1 | 0.003 | −0.05 ± 0.09 | −0.001 | +0.000 | +0.2 ± 0.1 | 0.003 |
| coma −1 | coded ring grid | 0.021 | −0.019 / +0.007 | −0.008 / +0.004 | +0.004 / −0.002 | +0.002 | −0.001 | +3.6 ± 1.0 | 0.020 | −2.84 ± 0.56 | +0.002 | −0.000 | +3.1 ± 1.0 | 0.019 |
| coma −1 | plain ring grid | 0.006 | −0.002 / +0.000 | +0.006 / +0.002 | +0.003 / −0.000 | −0.001 | −0.000 | −0.9 ± 0.5 | 0.006 | +0.15 ± 0.18 | −0.001 | −0.000 | −1.0 ± 0.5 | 0.006 |
| coma +3 | coded ring grid | 0.058 | +0.021 / −0.009 | −0.038 / −0.008 | −0.032 / +0.003 | +0.013 | +0.013 | −22.7 ± 7.2 | 0.056 | +12.46 ± 1.41 | +0.007 | +0.014 | −22.2 ± 6.3 | 0.049 |
| coma +3 | plain ring grid | 0.017 | −0.011 / −0.003 | NaN / +0.004 | −0.003 / +0.003 | +0.019 | +0.002 | −2.0 ± 2.2 | 0.015 | +6.16 ± 0.42 | +0.012 | +0.003 | −1.1 ± 1.4 | 0.010 |
| astigmatism +2 | coded ring grid | 0.011 | −0.000 / −0.001 | +0.001 / +0.003 | +0.002 / +0.002 | +0.005 | +0.000 | +0.9 ± 0.5 | 0.011 | +1.73 ± 0.33 | +0.003 | −0.001 | +1.3 ± 0.5 | 0.010 |
| astigmatism +2 | plain ring grid | 0.004 | −0.000 / +0.000 | +0.001 / +0.000 | +0.000 / −0.000 | −0.001 | +0.000 | −0.4 ± 0.2 | 0.004 | −0.50 ± 0.09 | −0.000 | +0.000 | −0.6 ± 0.2 | 0.004 |
| curvature +2 | coded ring grid | 0.013 | −0.002 / +0.002 | +0.000 / +0.002 | +0.002 / +0.001 | +0.002 | +0.003 | +0.5 ± 0.4 | 0.013 | +0.46 ± 0.31 | +0.002 | +0.003 | +0.6 ± 0.4 | 0.013 |
| curvature +2 | plain ring grid | 0.004 | −0.001 / −0.000 | +0.001 / −0.000 | −0.000 / −0.000 | −0.001 | −0.000 | −0.4 ± 0.1 | 0.003 | −0.25 ± 0.12 | −0.001 | −0.000 | −0.4 ± 0.1 | 0.003 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | coded ring grid | 0.067 | +0.022 / −0.007 | −0.005 / −0.002 | −0.013 / +0.001 | −0.005 | +0.004 | −2.3 ± 2.3 | 0.067 | +6.82 ± 1.57 | −0.000 | +0.004 | −0.9 ± 2.3 | 0.065 |
| all: walk −6 mm + spherical +0.5 + coma +1 + astigmatism +1 + curvature +1 | plain ring grid | 0.028 | −0.001 / −0.000 | +0.004 / −0.004 | +0.012 / −0.002 | +0.012 | −0.001 | +0.5 ± 1.0 | 0.027 | +4.88 ± 0.68 | +0.013 | −0.002 | +1.0 ± 0.9 | 0.025 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | coded ring grid | 0.029 | +0.001 / +0.005 | −0.006 / +0.004 | −0.001 / +0.001 | +0.001 | −0.001 | +2.8 ± 1.0 | 0.029 | −5.99 ± 0.78 | +0.005 | −0.001 | +2.3 ± 0.9 | 0.026 |
| all with coma reversed: walk −6 mm + spherical +0.5 + coma −1 + astigmatism +1 + curvature +1 | plain ring grid | 0.020 | +0.006 / +0.004 | −0.008 / +0.001 | −0.004 / −0.004 | −0.008 | +0.000 | +0.0 ± 0.8 | 0.019 | −10.69 ± 0.32 | −0.003 | +0.002 | −0.0 ± 0.3 | 0.008 |
| two terms: walk −6 mm + coma −1 | coded ring grid | 0.030 | −0.027 / +0.006 | −0.007 / +0.006 | +0.004 / −0.006 | −0.005 | +0.003 | +5.9 ± 1.5 | 0.028 | −8.95 ± 0.50 | −0.003 | +0.001 | +2.4 ± 1.0 | 0.018 |
| two terms: walk −6 mm + coma −1 | plain ring grid | 0.020 | +0.000 / −0.000 | +0.003 / +0.005 | −0.008 / −0.004 | −0.010 | +0.002 | +1.3 ± 1.8 | 0.019 | −6.53 ± 0.27 | −0.003 | +0.000 | +0.7 ± 0.9 | 0.010 |
| coma −1 + curvature +1 | coded ring grid | 0.033 | −0.002 / +0.007 | +0.002 / −0.000 | +0.007 / −0.004 | −0.007 | −0.006 | +3.8 ± 1.3 | 0.032 | −7.49 ± 0.96 | −0.005 | −0.004 | +2.0 ± 1.2 | 0.028 |
| coma −1 + curvature +1 | plain ring grid | 0.012 | −0.003 / +0.002 | +0.016 / −0.001 | +0.012 / −0.003 | +0.001 | −0.001 | +2.0 ± 0.6 | 0.011 | −2.87 ± 0.31 | +0.001 | −0.002 | +1.0 ± 0.5 | 0.010 |
| black clipped at 0.06 (ideal lens) | chessboard | 0.017 | −0.003 / −0.001 | −0.002 / +0.002 | +0.003 / −0.001 | +0.004 | −0.001 | +1.0 ± 0.3 | 0.017 | +0.01 ± 0.12 | +0.004 | −0.001 | +1.0 ± 0.3 | 0.017 |
| black clipped at 0.15 (ideal lens) | coded ring grid | 0.016 | NaN / +0.005 | NaN / +0.003 | NaN / −0.000 | +0.007 | −0.006 | +9.3 ± 15.8 | 0.016 | −5.53 ± 2.54 | +0.009 | −0.006 | +9.8 ± 15.8 | 0.016 |
| black clipped at 0.15 (ideal lens) | plain ring grid | 0.005 | −0.001 / −0.000 | +0.002 / −0.001 | +0.002 / −0.001 | +0.000 | −0.001 | +3.1 ± 0.5 | 0.005 | +0.10 ± 0.12 | +0.000 | −0.001 | +3.2 ± 0.5 | 0.005 |
| black clipped at 0.15 (ideal lens) | chessboard | 0.034 | −0.003 / +0.000 | −0.004 / +0.002 | +0.002 / −0.001 | +0.005 | +0.000 | +1.2 ± 0.7 | 0.034 | −0.03 ± 0.25 | +0.005 | +0.000 | +1.1 ± 0.7 | 0.034 |
| gamma 0.7 (ideal lens) | chessboard | 0.017 | −0.008 / −0.000 | −0.003 / +0.003 | +0.004 / −0.000 | +0.003 | +0.001 | +0.9 ± 0.3 | 0.017 | +0.05 ± 0.13 | +0.003 | +0.001 | +0.9 ± 0.3 | 0.017 |
