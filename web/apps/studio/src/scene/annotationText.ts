/** The words of the 3-D view's annotations (`scene/Annotations.tsx`). */

import type { LightSpec } from "@etendue/wasm";

import { toMm, withUnit } from "../units";

/** An id as a label: separators as spaces, the first letter capital (`rig6_cam0` → `Rig6 cam0`). */
export function prettify(id: string): string {
  const words = id
    .split(/[_\-/.\s]+/)
    .filter((w) => w.length > 0)
    .join(" ");
  return words.length > 0 ? words[0]!.toUpperCase() + words.slice(1) : id;
}

const SHAPES: Record<string, string> = {
  annulus: "annulus",
  indirect_annular: "indirect ring",
  area: "area",
  point: "point",
  spot: "spot",
};

/** A light's second line: its kind, size where it has one, and power. */
export function lightCaption(light: LightSpec): string {
  const s = light.shape;
  const kind = SHAPES[s.type] ?? s.type;

  const size =
    s.type === "annulus" || s.type === "indirect_annular"
      ? ` r ${Math.round(toMm(s.inner_radius_m))}–${withUnit(toMm(s.outer_radius_m), 0, "mm")}`
      : s.type === "area"
        ? ` ${Math.round(toMm(s.size_m[0]))} × ${withUnit(toMm(s.size_m[1]), 0, "mm")}`
        : "";
  return `${kind}${size} · ${withUnit(light.power_w, 1, "W")}`;
}

/** A rig's second line: what it carries. */
export function rigCaption(cameras: number, lasers: number): string {
  const n = (k: number, one: string) => `${k} ${one}${k === 1 ? "" : "s"}`;
  return lasers > 0 ? `${n(cameras, "camera")} · ${n(lasers, "laser")}` : n(cameras, "camera");
}

/** The prefix (to an `_`) every one of `ids` shares, so their labels can leave it out ("" if none or one id). */
export function sharedPrefix(ids: readonly string[]): string {
  if (ids.length < 2) return "";
  let prefix = ids[0]!;
  for (const id of ids) while (!id.startsWith(prefix)) prefix = prefix.slice(0, -1);
  const cut = prefix.lastIndexOf("_");
  return cut > 0 && ids.every((id) => id.length > cut + 1) ? prefix.slice(0, cut + 1) : "";
}

/** Where a label goes on screen (normalised device coordinates), and on which side of its thing. */
export interface Callout {
  x: number;
  y: number;
  side: -1 | 1;
}

/**
 * Callouts for things seen at `points` (normalised device coordinates, x and y in −1…1): the
 * left half of them (by x) in a column left of everything, the rest in one to the right, each
 * column in its things' order of height and at least `spacing` apart, moved as little as that
 * allows, and kept within the screen's height.
 */
export function calloutLayout(
  points: readonly (readonly [number, number])[],
  spacing: number,
  margin = 0.12,
): Callout[] {
  const n = points.length;
  if (n === 0) return [];
  const byX = points.map((p, i) => [p[0], i] as const).sort((a, b) => a[0] - b[0]);
  const side = points.map((): -1 | 1 => 1);
  byX.forEach(([, i], k) => (side[i] = k < Math.ceil(n / 2) ? -1 : 1));
  const xs = points.map((p) => p[0]);
  const columnX = { [-1]: Math.max(-0.95, Math.min(...xs) - margin), [1]: Math.min(0.95, Math.max(...xs) + margin) };
  const out: Callout[] = points.map((p, i) => ({ x: columnX[side[i]!], y: p[1], side: side[i]! }));
  for (const s of [-1, 1] as const) {
    const column = out.map((c, i) => [c, i] as const).filter(([c]) => c.side === s);
    // Top down: each at its thing's height or below the one above it…
    column.sort((a, b) => b[0].y - a[0].y);
    const top = 0.92;
    let above = Infinity;
    for (const [c] of column) {
      c.y = Math.min(c.y, above - spacing, top);
      above = c.y;
    }
    // …then the column lifted, as a whole, off the bottom of the screen.
    const low = column.at(-1)?.[0].y ?? 0;
    if (low < -0.92) for (const [c] of column) c.y += -0.92 - low;
  }
  return out;
}
