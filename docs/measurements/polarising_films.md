# Polarising films on a render, against polarised light transport

Roadmap step 7 (ADR 0016). Blender does not trace polarisation: etendue applies the films to its image.
How far is that from a renderer that does trace it?

## Set-up

```bash
uv run --with mitsuba==3.9.1 --with numpy python tools/polarisation/reference.py   # writes reference.json, 10 s
cargo test --release -p etendue-cli --test polarising_films -- --ignored --nocapture
```

Measured 2026-12-22 on an Apple M4 Pro, Blender 5.2.2 (Cycles, Metal), Mitsuba 3.9.1
(`metal_ad_mono_polarized`), on branch `render/polarisation` from `0b680b4`.

One scene (`tools/polarisation/scene.json`): a matte print of reflectance 0.4 under 1 mm of clear glass, a
panel whose mirror image covers part of it, light and camera at about 40° and out of one plane, so the
reflection turns the polarisation. Eight pairs of films, all from one Blender render. Ideal films, the
only kind Mitsuba has. 160 × 120 px, compared in blocks of 10 × 10 px.

**The bar**, set before the first run: each block within 2 % of the reference, plus four times the
reference's error, plus 0.1 % of the brightest block.

## Result

| Film on the light | on the camera | Whole image | Worst block, of the bar | Outline blocks over the bar |
|---|---|---|---|---|
| none | none | −0.05 % | 0.52 | 0 |
| 30° | none | −0.13 % | 0.54 | 0 |
| none | 0° | −0.04 % | 0.55 | 0 |
| none | 90° | +0.02 % | 0.51 | 1 |
| 30° | 30° | −0.16 % | 0.55 | 0 |
| 30° | 120° | +0.05 % | 0.50 | 1 |
| 0° | 90° | +0.07 % | 0.53 | 1 |
| 75° | 40° | +0.05 % | 0.47 | 0 |

**PASS inside the cover's outline. One block on the outline misses the bar** in three of the eight cases,
by up to 1.32 times. The test was changed after that was seen: it applies the bar inside the outline and
prints the blocks on it.

- The films do not cause it. The same block is 14 % too bright with no film at all (0.0056 against
  0.0049; that passes only because the image is brighter, so the bar's 0.1 % is wider).
- The cause is the render's fast light through a cover: it approximates what comes in through the slab's
  sides (`cover_light` `next_event`). Blender's full path tracing of the same scene
  (`caustic`, 4096 samples) agrees with Mitsuba there: 0.0046 against 0.0049, and 0.0293 against 0.0292 in
  the next block.

## What the comparison changed

- **Light entering the cover.** At first a light's film was ignored on the way to the print. The whole
  image was then 1.3 % (30°, 120°) to 3.6 % (0°, 90°) too bright. The share that enters is now computed
  from the scene's lights. In an enclosure or under ambient light it is still ignored, because
  the lights' share of the print's light is not known there: expect errors of that size.
- **The reference** first lacked the slab's sides, and its film lay so close to the panel that rays
  skipped it.

## Not measured

Real films (extinction, colour, dependence on angle), a print that keeps some polarisation, light
mirrored twice, a panel seen directly (a unit test only), enclosures.
