/**
 * A blur field (`blurField`'s nodes) as an image: the total σ per node, the range the colour
 * scale spans, the pixels, the legend's ticks, and the numbers of a kernel (its principal axes).
 * Pure; the canvas and the SVG that draw it are `BlurMap.tsx`'s.
 */

import type { BlurField } from "@etendue/wasm";

/** Values per node of `BlurField.nodes`. */
export const STRIDE = 6;
/** Flags: on the target's paper, on its plane off the paper, nothing seen. */
export const ON_PAPER = 3;
export const ON_PLANE = 1;

/** The grid of a map across an image of `width × height` px: 64 columns, the image's aspect. */
export function gridFor(width: number, height: number, columns = 64): { nx: number; ny: number } {
  const nx = Math.max(2, columns);
  return { nx, ny: Math.max(2, Math.round((nx * height) / Math.max(1, width))) };
}

/** The total blur σ at each node, px (`√((sxx + syy)/2 + gaussian²)`); NaN where nothing is seen. */
export function sigmaMap(field: BlurField): Float64Array {
  const out = new Float64Array(field.nx * field.ny);
  const g2 = field.gaussian_sigma_px ** 2;
  for (let n = 0; n < out.length; n++) {
    const o = n * STRIDE;
    const seen = field.nodes[o + 5]! > 0;
    out[n] = seen ? Math.sqrt((field.nodes[o]! + field.nodes[o + 2]!) / 2 + g2) : NaN;
  }
  return out;
}

/** The σ range over the nodes flagged at least `minFlag`; null when there are none. */
function rangeOf(field: BlurField, sigma: Float64Array, minFlag: number): { min: number; max: number } | null {
  let min = Infinity;
  let max = -Infinity;
  for (let n = 0; n < sigma.length; n++) {
    const v = sigma[n]!;
    if (!(field.nodes[n * STRIDE + 5]! >= minFlag) || !Number.isFinite(v)) continue;
    min = Math.min(min, v);
    max = Math.max(max, v);
  }
  return max >= min ? { min, max } : null;
}

/** The σ range of the target's paper; null when none of it is in view. */
export const paperRange = (field: BlurField, sigma: Float64Array) => rangeOf(field, sigma, ON_PAPER);

/** The colour scale: from 0 to the largest σ over the whole visible plane; null when nothing is seen. */
export function sigmaRange(field: BlurField, sigma: Float64Array): { min: number; max: number } | null {
  const seen = rangeOf(field, sigma, ON_PLANE);
  return seen === null ? null : { min: 0, max: seen.max };
}

/** Opacity of the ramp's low end (the trough stays visible against the background). */
const FLOOR_ALPHA = 0.04;
/** Opacity kept by a node on the plane but off the paper (the paper's outline marks it as well). */
const OFF_PAPER = 0.8;
/** How far the ramp's top is lightened toward white, so mid-scale reads on a dark canvas. */
const LIGHTEN = 0.5;

/** Where `v` sits in `range`, clamped to `[0, 1]` (0.5 for a range of one value). */
export function unit(v: number, range: { min: number; max: number }): number {
  const span = range.max - range.min;
  return span > 0 ? Math.min(1, Math.max(0, (v - range.min) / span)) : 0.5;
}

/** The ramp at `t` in `[0, 1]`: the one hue, lightening and gaining opacity with σ (`rgb` is the hue's colour). */
export function ramp(t: number, rgb: readonly [number, number, number]): [number, number, number, number] {
  const lift = (c: number) => Math.round(c + (255 - c) * LIGHTEN * t);
  return [lift(rgb[0]), lift(rgb[1]), lift(rgb[2]), FLOOR_ALPHA + (1 - FLOOR_ALPHA) * Math.sqrt(t)];
}

/**
 * The map as RGBA pixels, one per node, coloured by `ramp` over the panel's own background so that
 * it reads in a light and a dark theme. Off the paper the opacity is dimmed a little; nothing seen is clear.
 */
export function fieldPixels(
  field: BlurField,
  sigma: Float64Array,
  range: { min: number; max: number } | null,
  rgb: readonly [number, number, number],
): Uint8ClampedArray<ArrayBuffer> {
  const out = new Uint8ClampedArray(sigma.length * 4);
  if (range === null) return out;
  for (let n = 0; n < sigma.length; n++) {
    const v = sigma[n]!;
    if (!Number.isFinite(v)) continue;
    const dim = field.nodes[n * STRIDE + 5]! >= ON_PAPER ? 1 : OFF_PAPER;
    const [r, g, b, a] = ramp(unit(v, range), rgb);
    out.set([r, g, b, Math.round(255 * dim * a)], n * 4);
  }
  return out;
}

/** `v` px to a legend end: two decimals under 10, one above. */
export function formatSigma(v: number): string {
  return v < 10 ? v.toFixed(2) : v.toFixed(1);
}

/** The legend's labelled values: both ends and the middle. */
export function legendTicks(range: { min: number; max: number }): { at: number; value: number; label: string }[] {
  return [0, 0.5, 1].map((at) => {
    const value = range.min + at * (range.max - range.min);
    return { at, value, label: formatSigma(value) };
  });
}

/** The legend's gradient as a CSS `linear-gradient` of the map's ramp. */
export function legendGradient(rgb: readonly [number, number, number]): string {
  const stops = Array.from({ length: 9 }, (_, i) => {
    const [r, g, b, a] = ramp(i / 8, rgb);
    return `rgb(${r} ${g} ${b} / ${a.toFixed(3)})`;
  });
  return `linear-gradient(to right, ${stops.join(", ")})`;
}

/** The principal axes of a covariance `[xx, xy, yy]`: σ along the major and minor axis, px, and the major's angle, degrees. */
export function principalAxes(cov: readonly [number, number, number]): {
  major: number;
  minor: number;
  angleDeg: number;
} {
  const [xx, xy, yy] = cov;
  const mid = (xx + yy) / 2;
  const d = Math.hypot((xx - yy) / 2, xy);
  return {
    major: Math.sqrt(Math.max(0, mid + d)),
    minor: Math.sqrt(Math.max(0, mid - d)),
    angleDeg: (0.5 * Math.atan2(2 * xy, xx - yy) * 180) / Math.PI,
  };
}

/** The pixel `(u, v)` of an image of `width × height` px under a point at `(x, y)` of a box of `w × h`; null outside it. */
export function pixelUnder(
  x: number,
  y: number,
  box: { w: number; h: number },
  image: { width: number; height: number },
): [number, number] | null {
  if (x < 0 || y < 0 || x > box.w || y > box.h || box.w <= 0 || box.h <= 0) return null;
  // Pixel centres are integers: the image spans -0.5 to width - 0.5.
  return [(x / box.w) * image.width - 0.5, (y / box.h) * image.height - 0.5];
}

/** A polyline of pixel pairs `[u0, v0, u1, v1, …]` as SVG `points` over a `viewBox` of `-0.5 -0.5 width height` (the image in px). */
export function polylinePoints(line: ArrayLike<number>): string {
  const pts: string[] = [];
  for (let i = 0; i + 1 < line.length; i += 2) pts.push(`${line[i]!.toFixed(1)},${line[i + 1]!.toFixed(1)}`);
  return pts.join(" ");
}

/** The half-extent of a kernel's outline about its pixel, px (at least `floor`, for a drawing's scale). */
export function outlineReach(outline: readonly (readonly [number, number])[], floor = 0.5): number {
  return outline.reduce((m, [x, y]) => Math.max(m, Math.abs(x), Math.abs(y)), floor);
}

/**
 * The edge of the target's paper as segments `[x0, y0, x1, y1]` in image px: where a node on the
 * paper meets one that is not, a step at their midpoint across the node's row or column (the
 * map's resolution, not a contour). An outline of the paper at the grid's accuracy.
 */
export function paperEdge(field: BlurField): [number, number, number, number][] {
  const { nx, ny, width, height, nodes } = field;
  const on = (i: number, j: number) =>
    i >= 0 && j >= 0 && i < nx && j < ny && nodes[(j * nx + i) * STRIDE + 5]! >= ON_PAPER;
  // Pixel position of node `i` (of `n`) along an image side of `side` px; half a node beyond the ends.
  const at = (i: number, n: number, side: number) => (i * (side - 1)) / Math.max(1, n - 1);
  const hx = (width - 1) / Math.max(1, nx - 1) / 2;
  const hy = (height - 1) / Math.max(1, ny - 1) / 2;
  const out: [number, number, number, number][] = [];
  for (let j = 0; j < ny; j++) {
    for (let i = 0; i <= nx; i++) {
      if (on(i - 1, j) !== on(i, j)) {
        const x = at(i, nx, width) - hx;
        out.push([x, at(j, ny, height) - hy, x, at(j, ny, height) + hy]);
      }
    }
  }
  for (let i = 0; i < nx; i++) {
    for (let j = 0; j <= ny; j++) {
      if (on(i, j - 1) !== on(i, j)) {
        const y = at(j, ny, height) - hy;
        out.push([at(i, nx, width) - hx, y, at(i, nx, width) + hx, y]);
      }
    }
  }
  return out;
}
