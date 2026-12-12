# etendue-optics

The lens and blur model of [etendue](https://github.com/VitalyVorobyev/etendue): one home for the
lens, depth-of-field and blur math that etendue, calib-light and vision-guidance share.

- **Optics** (`CameraOptics`): an ideal thick lens with entrance and exit pupils (pupil
  magnification `m_p`), focused at a distance measured from the image plane, behind a sensor
  tilted about one axis or both. Its cardinal points, images and sensor readout.
- **The defocus footprint** of a point: its covariance (px²) and its centroid's offset from the
  chief ray, in closed form, exact for an ideal lens at any tilt and `m_p`.
- **The plane of best focus**, the circle of confusion (`4σ` of the footprint), the depth of field,
  and the Airy disc (first-zero diameter, and its best-fit Gaussian `σ = 0.42 λ N_w`).
- **The blur budget** in calibration-rs's detector vocabulary:
  `Σ = k_d² Σ_defocus + (σ_airy² + σ_floor² + 1/12) I` px², with `sigma_px = √(tr Σ / 2)`.

It depends on `nalgebra` 0.34 and `libm` only (serde behind the `serde` feature). Every
transcendental goes through `libm`, so a wasm build matches the native one bit for bit. The
crate documentation states the conventions (frames, focus distance, tilt, units). Documentation:
<https://vitalyvorobyev.github.io/etendue>.
