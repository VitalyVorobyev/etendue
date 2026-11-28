# etendue-cli

The `etendue` command line of [etendue](https://github.com/VitalyVorobyev/etendue), and the
`etendue_cli` library behind it (the studio's desktop app calls the same library).

```text
etendue validate   <scene> [scenario]              check a cell and its scenario
etendue project check <folder>                     check a project: manifest, cells, library
etendue library    list | check | import | init    the component library
etendue bake       <scene> <scenario> -o <file>    every frame's pose at every sample
etendue export     <scene> <scenario> …            captures, trajectory, motion report
etendue scenario   from-poses | sphere | plan      scenarios from TCP poses, a pose sphere, the planner
etendue gt         <scene> <scenario> -o <dir>     ground truth as a calibration-rs dataset
etendue render     <scene> <scenario> -o <dir>     Blender renders on the real camera models
etendue detect     <dir>                           board and laser-stripe detection, checked against the truth
etendue calibrate  <dir>                           calibrate a dataset with calibration-rs and score it against the truth
etendue real       calibrate | twin | split-half   real datasets: calibrate, build the simulated twin, compare
```

Rendering needs Blender 5.2 (any 5.2.x). Documentation, with every flag:
<https://vitalyvorobyev.github.io/etendue/cli.html>.
