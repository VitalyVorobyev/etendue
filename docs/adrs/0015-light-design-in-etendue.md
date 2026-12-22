# ADR 0015: Light Design Is a Crate of etendue

- Status: Accepted (2026-12-22, owner's decision)
- Date: 2026-12-22
- Supersedes ADR 0014; amends ADR 0013 (its rule that calib-light owns light design)

## Context

ADR 0013 gave light design to calib-light and ADR 0014 joined the two studios by running
calib-light's server beside etendue's. In use the seam cost more than the split saved:
- the hand-offs broke with every release: etendue refused calib-light's current station documents and
  its latest server, and the search had a page in neither studio;
- the predictor needs the scene, the captures, the prints and the photometric document, all etendue's,
  so each score wrote them out in a second form and read them back with a second reader;
- a user who changes a light wants the consequence at once, not after starting a server.

## Decision

1. **`etendue-light` holds the light design**: calib-light's cell predictor (the light field, the
   marker model, the yield model with its fitted coefficients) and its light search, on etendue's
   scene, baked captures, prints and photometric document. calib-light's parsers, target layouts and
   geometry are not carried over; etendue's own are used, so the ringgrid version conflict is gone.
2. **It sits above `etendue-synth` and below `etendue-cli`**, native only. It reads no file. The shared
   formulas stay in `etendue-optics` and `etendue-radiometry` (ADR 0012, 0013).
3. **The search varies the lights and nothing else.** The predictor was not checked for other
   finishes and ranks a white kit wrongly, so the enclosure and the kit stay as they are.
4. **It says what it does not know**: a target other than a coded ring grid is refused, and a cell
   outside the range checked against renders is named as such, in the score and in each suggestion.
5. **A light is opaque to the search, though not to the predictor.** The predictor adds the lights as
   if each were transparent. A search that did not know found a faint ring over a bright one, predicted
   97.8 % and rendered black. Set-ups with one light in another's way are therefore not allowed, and a
   user's own cell with one is named as outside the range.
6. **The Light workspace, the server management and the version pin are removed.** The CLI's
   `station import` stays: it reads designs made before.

Not carried over: the sector masks, the fleet and sweep tools, the earlier optimisers, and the
structured-light term of the centre error, which was twice too large on white cells.

calib-light goes on: its crates (radiometry, sources, materials and polarisation, sensor, detector
evaluation, the station and volume studies) are most of it and stay its own. What moved is the cell
predictor, its search and the views on them; its copy of those is not developed further.

## Consequences

- One model, checked marker by marker against calib-light's before anything was removed
  (`docs/measurements/etendue_light.md`).
- A refit of the yield model is etendue's work, with etendue's renders, in one repository.
- What stands wholly outside an enclosure no longer takes light in it. calib-light counted it.
