# Light design in etendue: the port, the search, and renders of what it says

Roadmap step 6 (ADR 0015). calib-light's predictor and light search are now the crate
`etendue-light`. Three questions: does it predict what calib-light predicted, is the prediction what
a detector finds, and does the search find better lights?

## When and where

Measured 2026-12-22 on an Apple M4 Pro, Blender 5.2.2 (Cycles, Metal), on branch
`light/etendue-light`: the comparison with calib-light at `cf4ab6f`, the searches there and with the bar
for "better" of `ee7a07d`. calib-light is revision cd2021c (0.3.1). Other builds were running.

## The port

```bash
cargo test -p etendue-cli --test light          # a public cell, in CI
calib-light cell markers …                      # against `etendue light score --markers`, by hand
```

- **A public cell** (`examples/ringgrid_cover_ur5e` with a lens): the markers expected found agree to
  1.5e-7 of 85 in each of 9 captures.
- **Seven private lab cells** (three and six cameras, a light table and white enclosures; 1767 or 5410
  markers wholly in view), marker by marker. For six cells:

| Quantity | Largest difference |
|---|---|
| Chance that a marker is found | 2.2e-8 |
| Its pixel | 6.6e-8 px |
| Its paper's level | 1.3e-9 relative |
| The bound on its centre's precision | 7.5e-8 relative |
| Its blur σ | 9.8e-10 px |

- **The seventh differs on purpose.** calib-light let parts that stand wholly outside an enclosure (a
  machine base under its floor) take light in it. etendue leaves them out: the share found goes from
  68.29 % to 68.28 %, but the level of some markers by up to 87 %.

A score takes 0.03 to 0.5 s.

## The prediction against renders

The three-camera lab cell, 24 views, 1767 markers wholly in view. "Detected" counts the same markers:
those with a detected point within 4 px of the predicted pixel. Both are percentages.

| Light | Predicted | Detected | Difference |
|---|---|---|---|
| Light table, as designed | 97.2 | 94.3 | +2.9 |
| White enclosure, as designed | 95.1 | 95.2 | −0.1 |
| White enclosure, the panel first suggested | 97.0 | 94.6 | +2.4 |
| Open room, one 0.1 m panel beside the rig, 5 W | 95.3 | 92.6 | +2.7 |
| Open room, the ring table suggested for it | 96.4 | 94.1 | +2.3 |
| Light table dimmed to 0.12 W | 0.0 | 0.0 | 0.0 |

The prediction is right to about 3 points and mostly high. It does not rank lights that differ by less:
the white cell's suggestion was predicted 1.9 points better and came out 0.6 worse. No bar was set
before; the consequence is that a suggestion counts as better from 3 points.

The 5 W panel is mirrored with a hard edge across markers in 14 of 24 views, the ring table in 1. The
centres' RMS error against the truth was the same (0.17 to 0.20 px by camera, both), so fewer such
edges alone do not make a suggestion better.

## The search

**A fault that a render found.** The predictor adds the lights as if each were transparent. The first
search on the light-table cell laid a faint ring (0.46 W) 17.5 mm above a bright one (18.4 W), covering
it: predicted 97.8 %, detected 0 %, the image black. The search now refuses a set-up in which a light
stands in another's way (straight ahead of it, or between it and the target at any capture, with 1 cm to
spare), and a score names such lights in a user's cell.

With that rule, about 2000 set-ups each, at most 4 lights:

| Cell | Now | Best suggestion | Better? | Time |
|---|---|---|---|---|
| Three cameras, light table | 97.2 % | 96.4 % | no | 14 s |
| Six cameras, light table | 65.9 % | 66.9 % | no | 54 s |
| Three cameras, white enclosure | 95.1 % | 97.0 % | no (under 3 points) | 39 s |
| Six cameras, white enclosure | 66.0 % | 66.1 %, noise 0.0216 → 0.0182 px | by noise only | 37 s |
| Three cameras, table dimmed to 0.12 W | 0.0 % | 96.4 % | yes; rendered: 0 → 94.1 % | not timed |

The lab's light tables are already as good as this search gets. In the six-camera cells the lens blur
(2.8 px) limits the detection, not the light.

## Not measured

- The predicted centre noise of a suggestion against renders: the centres' error there is mostly not
  noise.
- Panels that shine on the target from inside an enclosure beyond the one case above; the studio says
  that these are outside the checked range.
