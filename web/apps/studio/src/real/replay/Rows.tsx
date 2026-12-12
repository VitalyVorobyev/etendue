/**
 * The replay cell panel's rows: a label, a number in its display unit, and the document's
 * complaint about it underneath. Values are stored in SI; `to`/`from` convert (`units.ts`).
 */

import { NumberInput } from "@vitavision/ui";
import type { ReactNode } from "react";

/** A grid of rows, one label column. */
export function Grid({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-[6.5rem_minmax(0,1fr)] items-center gap-x-2 gap-y-1.5">{children}</div>;
}

/** A row's label, and what is wrong with its value under it (spanning the row). */
export function Row({
  label,
  title,
  error,
  children,
}: {
  label: string;
  title?: string | undefined;
  error?: string | undefined;
  children: ReactNode;
}) {
  return (
    <>
      <span className="truncate text-xs text-fg-muted" title={title ?? label}>
        {label}
      </span>
      <div className="min-w-0">{children}</div>
      {error && (
        <p role="alert" className="col-span-2 -mt-1 text-[11px] text-defect">
          {error}
        </p>
      )}
    </>
  );
}

/** A number in its display unit: `to` shows the stored value, `from` stores the typed one. */
export function NumRow({
  label,
  title,
  value,
  onChange,
  unit,
  precision = 2,
  min,
  max,
  integer = false,
  to = (v: number) => v,
  from = (v: number) => v,
  disabled = false,
  error,
}: {
  label: string;
  title?: string | undefined;
  value: number;
  onChange: (v: number) => void;
  unit?: string | undefined;
  precision?: number;
  min?: number | undefined;
  max?: number | undefined;
  integer?: boolean;
  to?: (v: number) => number;
  from?: (v: number) => number;
  disabled?: boolean;
  error?: string | undefined;
}) {
  return (
    <Row label={label} title={title} error={error}>
      <NumberInput
        aria-label={title ?? label}
        aria-invalid={error ? true : undefined}
        className="h-7 text-xs tabular-nums"
        value={to(value)}
        unit={unit}
        precision={integer ? 0 : precision}
        min={min}
        max={max}
        step={integer ? 1 : "any"}
        disabled={disabled}
        onValueChange={(v) => onChange(from(integer ? Math.round(v) : v))}
      />
    </Row>
  );
}
