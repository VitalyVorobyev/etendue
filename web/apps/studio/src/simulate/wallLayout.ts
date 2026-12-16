/**
 * The Simulate workspace's layout: the 3-D view and the camera wall side by side (or stacked),
 * the side panels open or folded away, and how the wall arranges its cameras. Pure, and
 * remembered across reloads.
 */

export type Orientation = "horizontal" | "vertical";

export interface SimLayout {
  /** `horizontal`: 3-D view | camera wall; `vertical`: the wall under the view. */
  orientation: Orientation;
  /** Whether the settings panel (left) shows. */
  left: boolean;
  /** Whether the results panel (right) shows. */
  right: boolean;
}

export const DEFAULT_LAYOUT: SimLayout = { orientation: "horizontal", left: true, right: true };

const KEY = "etendue-studio:simulate-layout";

/** The layout `raw` (stored JSON) describes, the default where it says nothing valid. */
export function parseLayout(raw: string | null): SimLayout {
  if (!raw) return DEFAULT_LAYOUT;
  try {
    const v = JSON.parse(raw) as Partial<SimLayout>;
    return {
      orientation: v.orientation === "vertical" ? "vertical" : "horizontal",
      left: v.left !== false,
      right: v.right !== false,
    };
  } catch {
    return DEFAULT_LAYOUT;
  }
}

export function loadLayout(): SimLayout {
  try {
    return parseLayout(localStorage.getItem(KEY));
  } catch {
    return DEFAULT_LAYOUT;
  }
}

export function saveLayout(layout: SimLayout): void {
  try {
    localStorage.setItem(KEY, JSON.stringify(layout));
  } catch {
    // Remembering the layout is a convenience.
  }
}

/** The camera shown alone after a click on `camera`'s tile: it, or every camera again. */
export function toggleFocus(focus: string | null, camera: string): string | null {
  return focus === camera ? null : camera;
}

/**
 * Columns and rows for `n` tiles of image aspect `aspect` (width / height) in a `width` ×
 * `height` box, each tile with a `header` px bar and `gap` px between: the arrangement whose
 * tiles are largest. Ties go to more columns. Without a measured box, the canonical one: a
 * row up to three cameras, then two rows (3×1, 3×2).
 */
export function fitGrid(
  n: number,
  box: { width: number; height: number } | null,
  aspect = 4 / 3,
  header = 32,
  gap = 8,
): { cols: number; rows: number } {
  if (n <= 0) return { cols: 1, rows: 1 };
  if (!box || box.width <= 0 || box.height <= 0) {
    const cols = n <= 3 ? n : Math.ceil(n / 2);
    return { cols, rows: Math.ceil(n / cols) };
  }
  let best = { cols: n, rows: 1, area: -1 };
  for (let cols = n; cols >= 1; cols--) {
    const rows = Math.ceil(n / cols);
    const cellW = (box.width - gap * (cols + 1)) / cols;
    const cellH = (box.height - gap * (rows + 1)) / rows - header;
    if (cellW <= 0 || cellH <= 0) continue;
    // The image fits the cell at its aspect.
    const w = Math.min(cellW, cellH * aspect);
    const area = w * (w / aspect);
    if (area > best.area * 1.0001) best = { cols, rows, area };
  }
  return best.area < 0 ? fitGrid(n, null) : { cols: best.cols, rows: best.rows };
}
