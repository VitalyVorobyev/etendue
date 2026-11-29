/**
 * Gate G23.3 (P23): one way to show a kernel error. No pane builds its own callout from a
 * failure, and no action builds its own toast from one: they go through `KernelError` and
 * `toastFailure` (`./KernelError.tsx`).
 */

import { describe, expect, it } from "vitest";

const sources = import.meta.glob(["../**/*.ts", "../**/*.tsx", "!../**/*.test.ts", "!../**/*.d.ts"], {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

/** The two homes of a kernel error: its description, and its display. */
const OWN = ["../kernel/etendue.ts", "./KernelError.tsx"];

function offenders(pattern: RegExp): string[] {
  return Object.entries(sources)
    .filter(([path, text]) => !OWN.includes(path) && pattern.test(text))
    .map(([path]) => path);
}

describe("kernel errors", () => {
  it("are read through the kernel's own description", () => {
    expect(Object.keys(sources).length).toBeGreaterThan(100);
    // A raw message of a kernel error (its first line, or all of it) instead of describeFailure.
    expect(offenders(/e\.message\.split\("\\n"\)/)).toEqual([]);
  });

  it("show in panes as a KernelError", () => {
    // A callout titled with a failure's title, or saying the kernel refused something.
    expect(offenders(/<Callout[^>]*title=\{failure\.title\}/)).toEqual([]);
    expect(offenders(/<Callout[^>]*title="The kernel/)).toEqual([]);
    expect(offenders(/<Callout[^>]*title="Cannot (generate|suggest)/)).toEqual([]);
  });

  it("show after an action as toastFailure", () => {
    expect(offenders(/toast\(\{[^}]*describeFailure/s)).toEqual([]);
    expect(offenders(/description: (failure|f)\.message/)).toEqual([]);
  });
});
