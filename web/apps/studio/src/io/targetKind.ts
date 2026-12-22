import type { TargetSpec } from "@etendue/wasm";

/** What kind of target it is: a board's or a print's kind, or a plain rectangle. */
export function targetKind({ geometry: g }: TargetSpec): string {
  return g.type === "board" ? g.board.kind : g.type === "printed" ? g.target.kind : "rectangle";
}
