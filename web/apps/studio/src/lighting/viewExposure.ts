/**
 * The 3-D view's own exposure. The shared exposure (`exposure.ts`) keys the target's white, which
 * suits the camera previews: an e-paper white reflects about 0.2, so a white cell's walls (0.9),
 * its floor and a white-painted robot land about 4.5 times over it, high on AgX's shoulder
 * (`viewTone.tsx`), where everything reads as one flat white. The view therefore caps its
 * exposure so the brightest large matte surface it shows is drawn at {@link BRIGHT_KEY}, about
 * 0.8 of the display's white, keeping the shading range below it. The previews keep the
 * target-keyed exposure: nothing here touches them.
 *
 * The brightest matte surface is the larger of two radiances: an enclosure's walls at their
 * solved radiance (a high percentile over the patches, so a hot spot over a strip does not set
 * it), and white paint ({@link PAINT_WHITE}) lit as the brightest target is (the meter's own
 * light, `meterWhite` with that albedo): a robot's paint or a white part under the cell's light.
 */

import type { CellPatches } from "@etendue/wasm";

import { WHITE_KEY } from "./exposure";
import { type LightingState, targetExposure } from "./store";

/** The 3-D view's exposure over the previews' (AgX's white compression undone at the metered white). */
export const VIEW_GAIN = 1.5;

/** The linear level AgX draws at 0.8 of the display's white: where the brightest matte surface goes. */
export const BRIGHT_KEY = 1.06;

/** The albedo of white paint (a white robot, a white part), for the view's cap. */
export const PAINT_WHITE = 0.9;

/** The share of the walls' patches (by count) at or below the radiance that keys the view. */
export const WALLS_PERCENTILE = 0.75;

/**
 * The radiance (W/(m²·sr)) that keys the view of `patches`' walls: the {@link WALLS_PERCENTILE}
 * quantile of their patches' radiances, open faces left out; `null` when nothing is lit.
 */
export function wallsKey(patches: CellPatches | null): number | null {
  if (!patches) return null;
  const all: number[] = [];
  for (const f of patches.faces) for (const l of f.radiance) if (l > 0) all.push(l);
  if (all.length === 0) return null;
  all.sort((a, b) => a - b);
  return all[Math.min(all.length - 1, Math.floor(WALLS_PERCENTILE * all.length))]!;
}

/** The brightest large matte surface's radiance: the larger of the given ones; `null` when none is. */
export function brightestMatte(...radiances: (number | null | undefined)[]): number | null {
  const lit = radiances.filter((l): l is number => typeof l === "number" && Number.isFinite(l) && l > 0);
  return lit.length > 0 ? Math.max(...lit) : null;
}

/**
 * How much the view's exposure is lowered from the shared one (times `gain`, {@link VIEW_GAIN}): 1 when the brightest matte surface already lands at or below {@link BRIGHT_KEY},
 * less when it would land over it. Taken from the metered white (`metered`) and the brightest
 * surface (`brightest`), whose ratio a light's power does not change: a locked exposure keeps
 * showing a change of power in the view as it does in the previews.
 */
export function viewScale(metered: number | null, brightest: number | null, gain: number): number {
  if (metered === null || brightest === null || !(metered > 0) || !(brightest > 0)) return 1;
  // At the metered exposure (WHITE_KEY / metered) the brightest surface lands at gain·WHITE_KEY·brightest/metered.
  return Math.min(1, (BRIGHT_KEY * metered) / (gain * WHITE_KEY * brightest));
}

/**
 * The 3-D view's exposure multiplier: the target frame's (metered or locked, `store.ts`), times
 * {@link VIEW_GAIN}, capped by {@link viewScale}. The camera previews never take it.
 */
export function viewExposure(state: LightingState): number {
  return VIEW_GAIN * targetExposure(state) * viewScale(state.metered, state.brightest, VIEW_GAIN);
}
