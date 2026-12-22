# A change of light without a render

Roadmap step 5. A render keeps each light's part of the image apart (Cycles light groups), so the
image at other powers is a weighted sum of what is there; a change of exposure or gain starts from
the same linear image. Two questions: is the weighted image a fresh render's, and how long is the wait?

## When and where

Measured 2026-12-22 on an Apple M4 Pro, Blender 5.2.2 (Cycles, Metal), on branch
`studio/instant-light`, on top of `6c06913`, with this record's own change applied. Other builds were
running (load average 45–100).

## The image: `remix`

```bash
cargo test --release -p etendue-cli --test remix -- --ignored --nocapture
```

`examples/ringgrid_cover_ur5e` (a covered ring grid), its ring light, an added panel light and an
ambient light; one capture, 1280 × 1024, 64 samples. Rendered once at 4 W, 2 W and 0.3 W/(m²·sr),
weighted to 7 W, 0.5 W and 0.1, and compared with two fresh renders at those values, of other seeds.
The bars were set before the first run.

| Quantity | Bar | Measured |
|---|---|---|
| Mean level against the fresh renders | within 0.5 % | +0.009 % |
| Worst of 8 × 8 blocks | within 0.5 % + 4 × the fresh renders' own spread (0.035 %) | 0.203 % |
| Difference to a fresh render, over the fresh renders' own | at most 1.5 | 1.042 |
| The groups' sum against Blender's own image, RMS over the mean | below 1e-5 | 1.3e-7 |
| A light moved by 50 mm | refused, not made up | refused |

**PASS.** The pipeline took 1.8 s for the weighted image and 8.8 s for a fresh one.

## The wait: the six-camera station cell

One camera, 720 × 540, blurred, target and laser frame, quick quality, as in
[try_render_detect.md](try_render_detect.md). Three changes of the light in one process, on the loaded
machine; the time from the request to the image, and to the end of the detection:

| Ring centres | Image | Detection done |
|---|---|---|
| ellipses | 2.9–3.7 s | 4.2–6.0 s |
| photometric | 2.0–3.0 s | 6.4–9.1 s |

In the studio, on a more loaded machine, the same session waited 31.6 s for its first render (Blender),
then 24.4 s for a new light power and 12.6 s for a new exposure, both without Blender and with
photometric centres. The load moves these figures by a factor of several; no idle-machine figure was
taken.

## Reading it

- A sampling profile of one change (ellipse centres, 3.8 s): the lens blur 47 %, asking Blender for its
  version 15 % (now asked once per process), the rest mostly the detection.
- A photometric fit of the ring centres is the longest part when it is on.
- In a cell with an enclosure a change of power still renders: its walls are baked with every light in
  them. Exposure and gain need no render there.
