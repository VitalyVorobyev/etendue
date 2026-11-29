/**
 * The small pieces the Real workspace's tables share: a number that carries the report's own
 * value (`data-value`, so a test reads back exactly what the report holds), and a ratio tinted
 * when real and twin disagree.
 */

import type { ReactNode } from "react";

import { RATIO_BAND, offBand } from "./compare";

/** `text`, the display of `value`, with the value itself as `data-value`. */
export function Num({ value, children }: { value: number | null | undefined; children: ReactNode }) {
  return <span data-value={value == null ? "null" : String(value)}>{children}</span>;
}

/** A ratio to two decimals, tinted outside {@link RATIO_BAND}. */
export function Ratio({ value, title }: { value: number | null | undefined; title?: string }) {
  const off = offBand(value);
  if (off === null || value == null) return <Num value={value}>—</Num>;
  const text = value.toFixed(2);
  return off ? (
    <span
      className="rounded-sm bg-warn/15 px-1 text-warn"
      data-off="true"
      title={title ?? `Outside ${RATIO_BAND.low}–${RATIO_BAND.high}`}
    >
      <Num value={value}>{text}</Num>
    </span>
  ) : (
    <Num value={value}>{text}</Num>
  );
}

/** A score to two decimals ("—" when undefined). */
export function score(v: number | null | undefined): string {
  return v == null || !Number.isFinite(v) ? "—" : v.toFixed(2);
}
