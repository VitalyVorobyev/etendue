# etendue-synth

Synthetic calibration data for [etendue](https://github.com/VitalyVorobyev/etendue).

- **Ground truth**: every board corner and laser-stripe point projected into every camera at
  every capture, with visibility (in the image, facing, and not hidden by the robot's own links
  or a part: self-occlusion against the renderer's meshes), and emitted as a calibration-rs
  `DatasetSpec` plus `gt.json`.
- **Targets** as calib-targets prints them: chessboard, ChArUco, marker boards, PuzzleBoard and
  the PuzzlePole, as cells for the renderer and one mesh for Blender and the web.
- **Pose generation and planning**: sphere pose sets, the pose planner and its noise model, and
  the twin of a real calibration.
- **Rendering support**: the canonical pinhole a renderer draws for each camera and the remap
  table onto the real camera model (distortion, Scheimpflug tilt), render jobs, and a sensor model
  (exposure, noise, quantisation). EXR and PNG I/O are behind the `images` feature.

Documentation: <https://vitalyvorobyev.github.io/etendue>.
