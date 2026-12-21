/**
 * The 3-D view's backdrop, as a photographer's studio sweep: a floor under the cell that takes its
 * light and the key light's shadows and fades, away from the cell, into a backdrop graded from the
 * horizon up (`ViewBackdrop.tsx`). A display aid: the previews never see it.
 *
 * The backdrop is unlit: it is drawn at a fixed shade of the display under any exposure, so its
 * radiance is what three.js's AgX curve (`viewTone.tsx`) maps to that shade, divided by the
 * exposure ({@link radianceFor}).
 */

/** three.js's AgX for a grey of radiance `x` (exposure applied): the display's value, sRGB-encoded in `[0, 1]`. */
export function agxGrey(x: number): number {
  const MIN_EV = -12.47393;
  const MAX_EV = 4.026069;
  const t = Math.min(1, Math.max(0, (Math.log2(Math.max(x, 1e-10)) - MIN_EV) / (MAX_EV - MIN_EV)));
  const t2 = t * t;
  const t4 = t2 * t2;
  const s = 15.5 * t4 * t2 - 40.14 * t4 * t + 31.96 * t4 - 6.868 * t2 * t + 0.4298 * t2 + 0.1191 * t - 0.00232;
  const linear = Math.min(1, Math.max(0, s) ** 2.2);
  return linear <= 0.0031308 ? 12.92 * linear : 1.055 * linear ** (1 / 2.4) - 0.055;
}

/** The radiance (exposure applied) AgX draws at the display value `display` (sRGB, in `(0, 1)`). */
export function radianceFor(display: number): number {
  let lo = -12.47393;
  let hi = 4.026069;
  for (let i = 0; i < 60; i++) {
    const mid = 0.5 * (lo + hi);
    if (agxGrey(2 ** mid) < display) lo = mid;
    else hi = mid;
  }
  return 2 ** (0.5 * (lo + hi));
}

/** One theme's backdrop: the display's shade at the horizon and at the zenith, and the floor's albedo. */
export interface Backdrop {
  horizon: number;
  zenith: number;
  floor: number;
}

/**
 * The backdrop of each theme: a charcoal sweep under the dark theme, a pale grey one under the
 * light theme, the floor a matte grey that takes the key light's shadows.
 */
export const BACKDROPS: Record<"dark" | "light", Backdrop> = {
  dark: { horizon: 0.2, zenith: 0.07, floor: 0.06 },
  light: { horizon: 0.74, zenith: 0.9, floor: 0.28 },
};

/** The sweep's radius (m): far past any cell, well inside the view's far plane (100 m). */
export const BACKDROP_RADIUS = 40;

/**
 * Where the floor fades into the horizon, from the cell's centre (m): it starts past the cell
 * (twice its bounding radius, at least 2 m) and ends well before the sweep's edge.
 */
export function floorFade(cellRadius: number): { inner: number; outer: number } {
  const inner = Math.max(2, 2 * cellRadius);
  return { inner, outer: Math.max(inner + 6, 4 * inner) };
}

/**
 * The display's shade of the sweep at height fraction `t` (0 at the horizon, 1 at the zenith):
 * from the horizon's shade to the zenith's, fastest near the horizon as a lit studio wall is.
 */
export function sweepShade(b: Backdrop, t: number): number {
  const u = Math.min(1, Math.max(0, t));
  return b.horizon + (b.zenith - b.horizon) * Math.sqrt(u);
}
