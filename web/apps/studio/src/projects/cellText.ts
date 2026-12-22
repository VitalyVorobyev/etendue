/** A cell's one-line facts on the Projects page. */

import type { CellContents, Project } from "../io/project";
import type { CellResult } from "../kernel/real";
import { px } from "../units";

/** The project's folder on this computer, in the desktop app. */
export function projectFolder(p: Project): string | null {
  return p.source.absolute?.(p.root)?.replace(/\/+$/, "") ?? null;
}

const count = (n: number, one: string) => `${n.toLocaleString("en")} ${one}${n === 1 ? "" : "s"}`;

/** What people call a target's kind. */
const TARGETS: Record<string, string> = {
  chessboard: "chessboard",
  charuco: "ChArUco board",
  ringgrid: "ring grid",
  opencv_charuco: "ChArUco board",
  puzzle_board: "PuzzleBoard",
  puzzlepole: "PuzzlePole",
  marker_board: "marker board",
  rectangle: "plain target",
};

/** `6 cameras · 6 lasers · 1 light · ring grid`; what a cell has none of is left out. */
export function contentsText(c: CellContents): string {
  return [
    c.cameras > 0 && count(c.cameras, "camera"),
    c.lasers > 0 && count(c.lasers, "laser"),
    c.lights > 0 && count(c.lights, "light"),
    c.target && (TARGETS[c.target] ?? c.target),
  ]
    .filter(Boolean)
    .join(" · ");
}

/** `36 images · 3,626 features found · reprojection 0.056 px`, as far as the dataset goes. */
export function resultText(r: CellResult): string {
  return [
    count(r.images, "image"),
    r.features !== null && `${count(r.features, "feature")} found`,
    r.reprojectionPx !== null && `reprojection ${px(r.reprojectionPx, 3)}`,
  ]
    .filter(Boolean)
    .join(" · ");
}
