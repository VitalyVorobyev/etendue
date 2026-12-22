/**
 * The rows of "Render this pose"'s settings: a label, the value in its unit, and a mark when the
 * value overrides the photometric document's (a dot and a way back). Laid out by
 * {@link SettingRows}, one grid for the whole table so the fields line up.
 */

import { Button, NumberInput } from "@vitavision/ui";
import { RotateCcw } from "lucide-react";
import type { ReactNode } from "react";

/** The settings' grid: label, field, mark. */
export function SettingRows({ children }: { children: ReactNode }) {
  return <div className="grid grid-cols-[minmax(0,1fr)_8.5rem_3.25rem] items-center gap-x-2 gap-y-1">{children}</div>;
}

/** A value overrides the document's: a dot, said in words to a reader that cannot see it. */
export function OverrideMark({ text = "override" }: { text?: string }) {
  return (
    <>
      <span className="size-1.5 shrink-0 rounded-full bg-signal" title="Overrides the document" aria-hidden />
      <span className="sr-only">{text}</span>
    </>
  );
}

/** One value: the document's, or an override marked as such with a way back. */
export function Setting({
  name,
  label,
  unit,
  scale,
  document,
  value,
  min,
  onValue,
  disabled,
  placeholder = "not set",
}: {
  /** The value's name: the field's accessible name and its test id. */
  name: string;
  /** What the row shows of it (default: the name). */
  label?: ReactNode;
  unit: string;
  /** Display units per SI unit. */
  scale: number;
  document: number | null;
  value: number | null;
  min: number;
  onValue: (v: number | null) => void;
  disabled: boolean;
  /** What an empty field says. */
  placeholder?: string;
}) {
  const shown = value ?? document;
  return (
    <div className="contents" data-testid={`setting-${name}`}>
      <span className="min-w-0 truncate text-[11px] text-fg-muted">{label ?? name}</span>
      <SettingField
        name={name}
        unit={unit}
        scale={scale}
        shown={shown}
        min={min}
        onValue={onValue}
        disabled={disabled}
        placeholder={placeholder}
      />
      <span className="flex items-center justify-end gap-1">
        {value === null ? (
          <span className="sr-only">{document === null ? "not set" : "document"}</span>
        ) : (
          <>
            <OverrideMark />
            <Button
              size="sm"
              variant="ghost"
              className="size-6 px-0"
              icon={<RotateCcw className="size-3" />}
              aria-label={`${name}: the document's`}
              title="Back to the document's value"
              onClick={() => onValue(null)}
              disabled={disabled}
            />
          </>
        )}
      </span>
    </div>
  );
}

/** The value's field, in display units; empty, and saying so, where the document has none. */
export function SettingField({
  name,
  unit,
  scale,
  shown,
  min,
  onValue,
  disabled,
  placeholder = "not set",
}: {
  name: string;
  unit: string;
  scale: number;
  shown: number | null;
  min: number;
  onValue: (v: number) => void;
  disabled: boolean;
  /** What an empty field says. */
  placeholder?: string;
}) {
  return (
    <span className="min-w-0">
      <NumberInput
        aria-label={name}
        value={shown === null ? null : Number((shown * scale).toPrecision(4))}
        min={min}
        unit={unit}
        placeholder={placeholder}
        onValueChange={(v) => onValue(v / scale)}
        disabled={disabled}
        className="h-6 text-xs tabular-nums"
      />
    </span>
  );
}
