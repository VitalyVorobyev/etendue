import type { TargetSpec } from "@etendue/wasm";

/** A ring-grid `board` target's geometry. */
export type RinggridBoard = Extract<Extract<TargetSpec["geometry"], { type: "board" }>["board"], { kind: "ringgrid" }>;

/**
 * A ring grid's extent `[width, height]`, metres, as the kernel computes it
 * (`etendue-scene`'s `TargetGeometry::extent_m`): the markers' centres, their ink, and a margin of
 * half a pitch on every side.
 */
export function ringgridExtentM(board: RinggridBoard): [number, number] {
  const colStep = board.lattice === "rect" ? board.pitch_m : board.pitch_m * Math.sqrt(3);
  const rowStep = board.lattice === "rect" ? board.pitch_m : board.pitch_m * 1.5;
  const coded = (board.coding ?? "coded") === "coded";
  const ink = board.marker_outer_radius_m + (coded ? 0.5 * (board.marker_ring_width_m ?? 0) : 0);
  return [
    Math.max(0, board.long_row_cols - 1) * colStep + 2 * ink + board.pitch_m,
    Math.max(0, board.rows - 1) * rowStep + 2 * ink + board.pitch_m,
  ];
}
