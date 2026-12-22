# Try, render, detect: how long one attempt takes in the studio

Roadmap step 4. A characterisation, not a gate: no pass bar was set beforehand. It measures the wait
between changing something in the Cell workspace and seeing the image and the detection.

## When and where

- Measured 2026-12-22 on an Apple M4 Pro with Blender 5.2.2 (Cycles, Metal), on branch
  `studio/attempts`, on top of `86e6dd4`, with this record's own change applied.
- **Other work was running on the machine** (load average 45–63 while measuring). Read the times as
  upper bounds. One run each; no spread was measured.
- The studio's page was driven by Playwright, its native commands answered by the shell's own code
  through a temporary bridge that started one process per command. The packaged app was not used.
- The cell: the six-camera calibration station under a soft light table, a covered ring grid,
  no enclosure. One camera, 720 × 540, target and laser frame, **Quick** (32 samples,
  supersampling 1), at the scenario's first capture.

## Results

| Action | Wait | Found, of 153 in view | RMS from the truth |
|---|---|---|---|
| Render, ellipse centres, light 6.856 W | 14.2 s | 114 | 0.63 px |
| Same image, photometric centres | 9.6 s | 112 | 0.14 px |
| Light turned down to 2 W, rendered again | 14.1 s | 114 | 0.14 px |
| Put two attempts side by side | 0.6 s | | |

An earlier run of the same actions the same day gave 13.2, 7.0 and 14.6 s.

## Reading it

- **Blender is less than half of a render's wait.** In the third row its own clock ended at 5.6 s of the
  command's 13.7 s. The rest is starting Blender, the blur, the sensor and the detection; they were
  not timed apart.
- **A light's power needs no new Blender run.** Light adds linearly, so roadmap step 5 can take
  Blender's part, and its start, out of the third row. The detection stays.
- The found count is of markers in the image; before this change the strip divided by every point the
  ground truth holds over all cameras and poses (31 of 611 for an image that shows 54).
- **Not done:** cropping the render to the target. How much of Blender's 5.6 s is sampling, which is
  all a crop shortens, was not measured.
- These are synthetic images. The gap between ellipse and photometric centres is this blurred cell's,
  and says nothing of a real camera's accuracy.
