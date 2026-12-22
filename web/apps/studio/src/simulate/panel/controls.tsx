/**
 * The controls panel's small controls, beside `Rows`/`RowLabel` (the inspector's idiom): a path
 * that shows its end, a switch on one line with its explanation behind a hint, and a trailing
 * hint for a row.
 */

import { Input, InfoHint, Switch, cn } from "@vitavision/ui";
import { type ComponentProps, type ReactNode, useLayoutEffect, useRef } from "react";

/** A row's explanation, at the row's right end. */
export function RowHint({ label, children }: { label: string; children: ReactNode }) {
  return (
    <span className="ml-auto flex shrink-0 items-center pl-1">
      <InfoHint label={label}>{children}</InfoHint>
    </span>
  );
}

/**
 * A path in a field that shows its end (the folder or file name) while it is not being edited;
 * the whole path on hover.
 */
export function PathInput({ value, className, onBlur, ...rest }: ComponentProps<"input"> & { value: string }) {
  const ref = useRef<HTMLInputElement>(null);
  const toEnd = () => {
    const el = ref.current;
    if (el && document.activeElement !== el) el.scrollLeft = el.scrollWidth;
  };
  useLayoutEffect(toEnd, [value]);
  return (
    <Input
      ref={ref}
      value={value}
      title={value === "" ? undefined : value}
      spellCheck={false}
      className={cn("h-6 min-w-0 flex-1 px-2 font-mono text-[11px]", className)}
      onBlur={(e) => {
        onBlur?.(e);
        toEnd();
      }}
      {...rest}
    />
  );
}

/** A setting on one line: the switch, its name, and what it does behind a hint. */
export function SwitchLine({
  checked,
  onCheckedChange,
  label,
  hint,
  disabled,
}: {
  checked: boolean;
  onCheckedChange: (checked: boolean) => void;
  label: string;
  hint: ReactNode;
  disabled: boolean;
}) {
  return (
    <div className="flex min-w-0 items-center gap-2">
      <Switch
        checked={checked}
        onCheckedChange={onCheckedChange}
        label={<span className="text-xs">{label}</span>}
        className="items-center gap-2"
        disabled={disabled}
      />
      <RowHint label={`About ${label.toLowerCase()}`}>{hint}</RowHint>
    </div>
  );
}
