/**
 * The layout of a workspace that shows the cell (Cell, Evaluate): the 3-D view and the camera wall
 * side by side, stacked, or one of them alone; the controls panel open or folded away; and how the
 * wall arranges its cameras.
 * Pure, and remembered across reloads.
 */

export type Orientation = "horizontal" | "vertical";

export interface SimLayout {
  /** `horizontal`: 3-D view | camera wall; `vertical`: the wall under the view. */
  orientation: Orientation;
  /** Whether the controls panel (right) shows. */
  panel: boolean;
  /** Whether the 3-D view shows; without it the wall takes the whole main area. */
  view3d: boolean;
  /** Whether the camera wall shows; without it the 3-D view takes the whole main area. */
  wall: boolean;
}

/** Evaluate's: the images are what it is about. */
export const DEFAULT_LAYOUT: SimLayout = { orientation: "horizontal", panel: true, view3d: true, wall: true };

/** Cell's: the tree and the Inspector stand at its sides, so the cameras go under the 3-D view. */
export const CELL_LAYOUT: SimLayout = { ...DEFAULT_LAYOUT, orientation: "vertical" };

const KEYS = { cell: "etendue-studio:cell-layout", evaluate: "etendue-studio:simulate-layout" } as const;

/** The workspaces with a layout of their own. */
export type LayoutOwner = keyof typeof KEYS;

const fallbackOf = (owner: LayoutOwner) => (owner === "cell" ? CELL_LAYOUT : DEFAULT_LAYOUT);

/**
 * The layout `raw` (stored JSON) describes, `fallback` where it says nothing valid. A layout
 * stored before the one controls panel had a settings panel (`left`) and a results panel
 * (`right`): the panel shows unless both were folded away.
 */
export function parseLayout(raw: string | null, fallback: SimLayout = DEFAULT_LAYOUT): SimLayout {
  if (!raw) return fallback;
  try {
    const parsed = JSON.parse(raw) as unknown;
    if (typeof parsed !== "object" || parsed === null) return fallback;
    const v = parsed as Partial<Record<"orientation" | "panel" | "view3d" | "wall" | "left" | "right", unknown>>;
    // An old panel not mentioned was shown, as it was by default.
    const old =
      typeof v.left === "boolean" || typeof v.right === "boolean" ? v.left !== false || v.right !== false : null;
    const view3d = typeof v.view3d === "boolean" ? v.view3d : fallback.view3d;
    return {
      orientation:
        v.orientation === "vertical" || v.orientation === "horizontal" ? v.orientation : fallback.orientation,
      panel: typeof v.panel === "boolean" ? v.panel : (old ?? fallback.panel),
      view3d,
      // One of the two always shows.
      wall: !view3d || (typeof v.wall === "boolean" ? v.wall : fallback.wall),
    };
  } catch {
    return fallback;
  }
}

export function loadLayout(owner: LayoutOwner): SimLayout {
  try {
    return parseLayout(localStorage.getItem(KEYS[owner]), fallbackOf(owner));
  } catch {
    return fallbackOf(owner);
  }
}

export function saveLayout(owner: LayoutOwner, layout: SimLayout): void {
  try {
    localStorage.setItem(KEYS[owner], JSON.stringify(layout));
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
  header: number = TILE_CHROME.height,
  gap = WALL_GAP,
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

/** A tile's chrome around its image: the header bar and borders (px). */
export const TILE_CHROME = { width: 2, height: 35 } as const;

/**
 * A wall tile's chrome (more than two cameras): the borders only, its name drawn over the image,
 * so the images take the pane.
 */
export const WALL_CHROME = { width: 2, height: 2 } as const;

/** The gap around and between a wall's tiles, px. */
export const WALL_GAP = 4;

/** The chrome of a tile among `n`: a wall's (names over the images) past two. */
export function chromeOf(n: number): { width: number; height: number } {
  return n > 2 ? WALL_CHROME : TILE_CHROME;
}

/**
 * The image size, px, of a tile in a `cols` × `rows` grid filling `box` (`gap` px around and
 * between tiles), at the image's aspect `aspect`: as large as the cell allows, so the image fills
 * its tile with no bars. `null` before the box is measured.
 */
export function tileImage(
  box: { width: number; height: number } | null,
  cols: number,
  rows: number,
  aspect: number,
  gap = WALL_GAP,
  chrome: { width: number; height: number } = TILE_CHROME,
): { width: number; height: number } | null {
  if (!box || box.width <= 0 || box.height <= 0) return null;
  const cellW = (box.width - gap * (cols + 1)) / cols - chrome.width;
  const cellH = (box.height - gap * (rows + 1)) / rows - chrome.height;
  if (cellW <= 0 || cellH <= 0) return null;
  const width = Math.floor(Math.min(cellW, cellH * aspect));
  return { width, height: Math.floor(width / aspect) };
}
