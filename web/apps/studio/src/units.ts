/**
 * The studio's units (P23): every figure with a unit is formatted here, so a quantity reads the
 * same in every workspace. Arguments are SI as the documents store them (m, rad, s, W, a share),
 * unless the name says otherwise; what is shown:
 * - lengths in mm (`mm`), below a millimetre in µm (`um`), distances in a cell in m (`metres`);
 * - angles in degrees, without a space (`deg`);
 * - pixels (`px`), motion times in s (`seconds`), exposures in µs (`us`), short times in ms (`ms`);
 * - wavelengths in nm (`nm`, given in nm), laser power in mW (`mW`), shares in % (`percent`);
 * - radiance in W/(m²·sr) (`radiance`), irradiance in W/m² (`irradiance`);
 * - residuals in px (`residualPx`; `residual` for a column whose header names the unit);
 * - `withUnit` for a value already in its display unit.
 *
 * A value that is not finite shows as “—”, and a value that rounds to zero shows no sign.
 *
 * A field that edits a document's SI value in a display unit converts with `toMm`/`fromMm` and
 * their kin: the way back divides, so a typed `350` mm is the double `0.35` reads as.
 */

export const DEG = 180 / Math.PI;

/** `v` to `digits` decimals, then its unit (after a space, except for °). */
export function withUnit(v: number, digits: number, unit: string): string {
  if (!Number.isFinite(v)) return "—";
  let text = v.toFixed(digits);
  if (Number(text) === 0) text = (0).toFixed(digits);
  return unit === "°" ? `${text}°` : `${text} ${unit}`;
}

/** Metres as the mm a field shows, and the mm typed as metres. */
export const toMm = (m: number): number => m * 1e3;
export const fromMm = (v: number): number => v / 1e3;
/** Metres as µm, and back. */
export const toUm = (m: number): number => m * 1e6;
export const fromUm = (v: number): number => v / 1e6;
/** Seconds as ms, and back. */
export const toMs = (s: number): number => s * 1e3;
export const fromMs = (v: number): number => v / 1e3;
/** Radians as degrees, and back. */
export const toDeg = (rad: number): number => rad * DEG;
export const fromDeg = (d: number): number => d / DEG;

/** Metres, shown in mm. */
export const mm = (m: number, digits = 1): string => withUnit(m * 1e3, digits, "mm");
/** Metres, shown in µm. */
export const um = (m: number, digits = 1): string => withUnit(m * 1e6, digits, "µm");
/** Metres, shown in m. */
export const metres = (m: number, digits = 3): string => withUnit(m, digits, "m");
/** Radians, shown in degrees. */
export const deg = (rad: number, digits = 1): string => withUnit(rad * DEG, digits, "°");
/** Pixels. */
export const px = (v: number, digits = 1): string => withUnit(v, digits, "px");
/** Seconds, shown in s. */
export const seconds = (s: number, digits = 2): string => withUnit(s, digits, "s");
/** Seconds, shown in ms. */
export const ms = (s: number, digits = 1): string => withUnit(s * 1e3, digits, "ms");
/** Seconds, shown in µs (an exposure). */
export const us = (s: number, digits = 0): string => withUnit(s * 1e6, digits, "µs");
/** A wavelength given in nm. */
export const nm = (v: number, digits = 0): string => withUnit(v, digits, "nm");
/** Watts, shown in mW. */
export const mW = (w: number, digits = 0): string => withUnit(w * 1e3, digits, "mW");
/** A power in watts. */
export const watts = (w: number, digits = 2): string => withUnit(w, digits, "W");
/** A share (0–1), shown in %. */
export const percent = (share: number, digits = 0): string => withUnit(share * 100, digits, "%");

/** A radiance in W/(m²·sr). */
export const radiance = (v: number, digits = 2): string => withUnit(v, digits, "W/(m²·sr)");

/** An irradiance in W/m², to three significant figures (two below 1). */
export function irradiance(e: number): string {
  if (!Number.isFinite(e)) return "—";
  if (e === 0) return "0 W/m²";
  const text = e >= 100 ? e.toFixed(0) : e >= 10 ? e.toFixed(1) : e >= 1 ? e.toFixed(2) : e.toPrecision(2);
  return `${text} W/m²`;
}

/** A residual (px) without its unit: `digits` decimals, or exponent form below a thousandth. */
export function residual(v: number, digits = 4): string {
  if (!Number.isFinite(v)) return "—";
  return v !== 0 && Math.abs(v) < 1e-3 ? v.toExponential(2) : v.toFixed(digits);
}

/** A residual in pixels, as `residual`. */
export const residualPx = (v: number, digits = 4): string => (Number.isFinite(v) ? `${residual(v, digits)} px` : "—");
