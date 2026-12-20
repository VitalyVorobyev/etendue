import { Button, Tooltip } from "@vitavision/ui";
import type { ReactNode } from "react";

/**
 * A square icon button that toggles something in a view, with its name as `aria-label` and
 * what it does in a tooltip: pressed, it sits on the raised surface with a ring; released, it is
 * a quiet muted glyph. For a view's floating bar, where a row of text chips would be noise.
 */
export function IconToggle({
  label,
  hint,
  pressed,
  onPressedChange,
  icon,
  testId,
  data,
}: {
  /** Its accessible name: what it shows or does, in a few words. */
  label: string;
  /** The tooltip: the state and what a press does, in plain words. */
  hint: ReactNode;
  pressed: boolean;
  onPressedChange: (pressed: boolean) => void;
  icon: ReactNode;
  testId?: string | undefined;
  /** `data-*` attributes, for tests and diagnostics. */
  data?: Record<`data-${string}`, string | number | boolean | undefined> | undefined;
}) {
  return (
    <Tooltip content={hint}>
      <Button
        size="sm"
        variant={pressed ? "secondary" : "ghost"}
        className="w-7 px-0"
        icon={icon}
        aria-label={label}
        aria-pressed={pressed}
        data-testid={testId}
        onClick={() => onPressedChange(!pressed)}
        {...data}
      />
    </Tooltip>
  );
}

/** A hairline between groups of a view's bar. */
export function BarDivider() {
  return <span aria-hidden className="mx-0.5 h-4 w-px bg-line" />;
}
