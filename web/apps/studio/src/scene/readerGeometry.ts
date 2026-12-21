/**
 * The layout of an e-paper reader around its printed pattern, in the target's frame (metres; the
 * pattern at z = 0, +Z toward the cameras), for the 3-D view's drawing of the device
 * (`ReaderDevice.tsx`): the body from the maker's sizes (`einkDevices.ts`), its display recessed
 * under a raised bezel, its buttons, and the holder behind it that the robot's flange carries.
 * The display sits where the pattern is; a target on a robot's link is held on its flange (where
 * the link's origin is in the target's frame), by a clamp bar whose jaws wrap the body's edges,
 * an adapter plate and a flange adapter.
 */

import { Shape } from "three";

import type { EinkDeviceSpec } from "./einkDevices";

/** A rectangle: centre and size, metres. */
export interface Rect {
  cx: number;
  cy: number;
  w: number;
  h: number;
}

export interface ReaderLayout {
  /** The body's outline and corner radius. */
  body: Rect & { radius: number };
  /** The display's window through the front face (the active area and a millimetre round it). */
  window: Rect & { radius: number };
  /** z of the front face and of the back face; the display is at 0, below the front. */
  front: number;
  back: number;
  /** The bezel: a band round the window on the front face, this wide. */
  bezel: number;
  /** The buttons on the front face: centre and size each, raised `buttonRise`. */
  buttons: Rect[];
  buttonRise: number;
  /** The holder, for a reader on a robot's flange; `null` otherwise. */
  holder: Holder | null;
}

/** What holds a reader on a robot's flange. */
export interface Holder {
  /** The clamp bar across the back, through the flange's centre `y`, and the jaws that wrap the body's left and right edges. */
  clamp: { y: number; width: number; thickness: number; jaw: number; lip: number };
  /** The adapter plate behind the clamp bar, centred on the flange; and its thickness. */
  plate: Rect & { radius: number; thickness: number };
  /** The flange adapter: a cylinder about (`cx`, `cy`) from the plate's back (`from`) to the flange (`to`), and its radius. */
  flange: { cx: number; cy: number; radius: number; from: number; to: number };
}

/** Where a flange is in the target's frame: its centre (its axis along the target's Z). */
export type Flange = readonly [number, number, number];

/** How far the front face stands over the display, m. */
const RECESS = 0.0012;

/**
 * The layout of reader `dev` around a pattern spanning `pattern` (its bounds), held on a flange at
 * `flange` (in the target's frame), or standing free (`null`).
 */
export function readerLayout(dev: EinkDeviceSpec, pattern: Rect, flange: Flange | null): ReaderLayout {
  const mm = 1e-3;
  const w = Math.max(pattern.w + 14 * mm, dev.bodyWidthMm * mm);
  const h = Math.max(pattern.h + 14 * mm, dev.bodyHeightMm * mm);
  const cx = pattern.cx - dev.activeOffsetMm[0] * mm;
  const cy = pattern.cy - dev.activeOffsetMm[1] * mm;
  const window = {
    cx: pattern.cx,
    cy: pattern.cy,
    w: Math.min(w - 6 * mm, Math.max(pattern.w, dev.activeWidthMm * mm) + 2 * mm),
    h: Math.min(h - 6 * mm, Math.max(pattern.h, dev.activeHeightMm * mm) + 2 * mm),
    radius: 1.5 * mm,
  };
  const back = RECESS - dev.bodyThicknessMm * mm;
  const buttons: Rect[] = [];
  if (dev.buttonLayout === "side_bar" || dev.buttonLayout === "ergo_grip") {
    // In the wider margin, beside the display.
    const side = Math.sign(cx - pattern.cx) || 1;
    const margin = (w - window.w) / 2 + side * (cx - pattern.cx);
    const x = cx + side * (w / 2 - Math.min(9 * mm, margin / 2));
    for (const dy of [-36, -12, 12, 36]) buttons.push({ cx: x, cy: cy + dy * mm, w: 5.5 * mm, h: 16 * mm });
  } else if (dev.buttonLayout === "chin_bar") {
    const side = Math.sign(cy - pattern.cy) || -1;
    const margin = (h - window.h) / 2 + side * (cy - pattern.cy);
    const y = cy + side * (h / 2 - Math.min(9 * mm, margin / 2));
    for (const dx of [-27, -9, 9, 27]) buttons.push({ cx: cx + dx * mm, cy: y, w: 13 * mm, h: 4.5 * mm });
  }
  return {
    body: { cx, cy, w, h, radius: Math.min(8 * mm, Math.min(w, h) / 6) },
    window,
    front: RECESS,
    back,
    bezel: 2.5 * mm,
    buttons,
    buttonRise: 1 * mm,
    holder: flange && flange[2] < back ? holderAt(flange, back) : null,
  };
}

/** The holder of a reader whose back face is at z = `back`, on a flange at `flange` behind it. */
function holderAt([fx, fy, fz]: Flange, back: number): Holder {
  const mm = 1e-3;
  const clamp = { y: fy, width: 14 * mm, thickness: 5 * mm, jaw: 7 * mm, lip: 3.5 * mm };
  const thickness = 4 * mm;
  const from = back - clamp.thickness - thickness;
  return {
    clamp,
    plate: { cx: fx, cy: fy, w: 90 * mm, h: 70 * mm, radius: 6 * mm, thickness },
    flange: { cx: fx, cy: fy, radius: 31.5 * mm, from, to: Math.min(from, fz) },
  };
}

/** A rounded rectangle centred on (`cx`, `cy`), `w × h`, corners of `radius` (clamped to fit); counter-clockwise. */
export function roundedRect({ cx, cy, w, h }: Rect, radius: number): Shape {
  const r = Math.max(0, Math.min(radius, w / 2, h / 2));
  const [x0, y0, x1, y1] = [cx - w / 2, cy - h / 2, cx + w / 2, cy + h / 2];
  const s = new Shape();
  s.moveTo(x0 + r, y0);
  s.lineTo(x1 - r, y0);
  s.absarc(x1 - r, y0 + r, r, -Math.PI / 2, 0, false);
  s.lineTo(x1, y1 - r);
  s.absarc(x1 - r, y1 - r, r, 0, Math.PI / 2, false);
  s.lineTo(x0 + r, y1);
  s.absarc(x0 + r, y1 - r, r, Math.PI / 2, Math.PI, false);
  s.lineTo(x0, y0 + r);
  s.absarc(x0 + r, y0 + r, r, Math.PI, (3 * Math.PI) / 2, false);
  return s;
}

/** `rect` shrunk by `d` on every side. */
export function inset(rect: Rect, d: number): Rect {
  return { cx: rect.cx, cy: rect.cy, w: Math.max(0, rect.w - 2 * d), h: Math.max(0, rect.h - 2 * d) };
}
