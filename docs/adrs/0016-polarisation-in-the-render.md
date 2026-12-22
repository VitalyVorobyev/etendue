# ADR 0016: Polarising films are applied to the render, not traced

- Status: Accepted
- Date: 2026-12-22

## Context

A polarising film on a light and one across it on a camera remove a cover's glare. The scene could not
hold either, and Cycles, the renderer of ADR 0005, does not trace polarisation. Mitsuba 3 does.

## Decision

1. **A film is a property of a light or a camera** (`film`: axis, transmittance, extinction). Only a
   flat light (`area`, `annulus`) can wear one. A light's `power_w` stays its power before the film.
2. **Blender renders without films; Rust applies them to the image** (`etendue_synth::films`). The light
   goes in at its power behind its film. Then each canonical pixel is divided by what is known of its
   light:
   - scattered by a surface: unpolarised, so the camera's film passes its mean, and through a cover the
     share of each polarisation that leaves the glass;
   - a light seen directly: Malus;
   - a light mirrored in a clear cover: both films and the reflection between them
     (`etendue_radiometry::film_reflectance`). The render keeps the cover's mirror image apart already.
3. **A scene this cannot separate is refused**: a film on a light with an anti-glare cover, or with a
   glossy print that has no cover.
4. **Mitsuba is a check, not a second renderer** (user decision, 2026-12-22). `tools/polarisation` traces
   one small scene with polarised light; an ignored test compares.

## Consequences

- Turning a film needs no render: the studio makes the new image from the kept one.
- Left out: a print that keeps some polarisation, light mirrored twice, and, in an enclosure or under
  ambient light, the few per cent by which a light's film changes the light that enters a cover.
- The predicted score (`etendue-light`) does not know films and refuses such a cell.

## Alternatives considered

- **Mitsuba as the renderer**: a second set of materials, light tables, enclosures and noise to keep equal
  to Blender's.
- **Rendering each polarisation in Cycles**: it has no polarised materials, so a cover's reflection would
  have to be split by hand, per light and per angle.

## References

`docs/measurements/polarising_films.md`, ADR 0005, ADR 0013.
