# etendue-core

The optics kernel of [etendue](https://github.com/VitalyVorobyev/etendue): concrete `f64`
geometry and physics for camera, laser-triangulation and rig design.

- **Physical cameras**: a body, a sensor and a thick lens with pupils, focused at a distance
  (`PhysicalCamera`). Projection, blur (circle of confusion), depth of field, Scheimpflug tilt,
  and the equivalent pinhole it hands to calibration-rs.
- **Scenes to projection frames**: cameras placed at their entrance pupils, attached things
  re-expressed (`from_scene`).
- **Line lasers**: the fan plane, Gaussian beam width, and the stripe on a plane, a cylinder or a
  mesh.
- **Triangulation heads**: per-point samples, maps and sections of a camera–laser head, the
  Scheimpflug hinge rule and a head optimiser.
- **Radiometry**: a stripe's laser power to electrons in the peak pixel (Lambertian surface,
  entrance-pupil collection, QE, full well, read noise and dark current), its SNR and saturation
  over a head's window, and the exposure or power a target SNR needs.
- **Rigs**: per-voxel camera views and laser–camera pairs of a ring of cameras, and each camera's
  sharp range.

Camera models come from calibration-rs (`vision-calibration-core`). Every transcendental goes
through `libm`, so a wasm build matches the native one bit for bit. Documentation:
<https://vitalyvorobyev.github.io/etendue>.
