/**
 * The strip of attempts under the cameras: each render and re-detection of the open cell, newest
 * last, with what the detector found and what changed since the one before. A click shows one; its
 * Compare button puts it beside the one shown.
 */

import { ToggleChip } from "@vitavision/ui";
import { Columns2 } from "lucide-react";

import { type Attempt, differences, foundOf } from "../../state/attempts";
import { residual } from "../../units";

/** `found 45/45 · 0.12 px`. */
export function foundText(attempt: Attempt, camera: string | null = null): string {
  const { matched, inView, rmsPx } = foundOf(attempt, camera);
  return `found ${matched}/${inView}${rmsPx === null ? "" : ` · ${residual(rmsPx, 2)} px`}`;
}

/** What `attempt` was made with, in one line. */
export function settingsText(attempt: Attempt): string {
  return Object.entries(attempt.settings)
    .map(([k, v]) => `${k} ${v}`)
    .join(" · ");
}

export function AttemptStrip({
  attempts,
  shown,
  compared,
  generation,
  onShow,
  onCompare,
}: {
  attempts: readonly Attempt[];
  shown: number | null;
  compared: number | null;
  /** The studio's: an attempt of an earlier one is of the cell before a change. */
  generation: number;
  onShow: (n: number) => void;
  onCompare: (n: number | null) => void;
}) {
  return (
    <div
      className="flex shrink-0 gap-1 overflow-x-auto border-t border-line p-1 text-[11px]"
      role="group"
      aria-label="Attempts"
      data-testid="attempts"
    >
      {attempts.map((a, i) => {
        const changed = i === 0 ? [] : differences(attempts[i - 1]!.settings, a.settings);
        const what = i === 0 ? settingsText(a) : changed.length > 0 ? changed.join(", ") : "same settings";
        return (
          <div
            key={a.n}
            className={`flex w-48 shrink-0 flex-col gap-0.5 rounded-control border px-2 py-1 ${a.n === shown ? "border-signal bg-raised" : "border-line"}`}
            data-testid={`attempt-${a.n}`}
          >
            <button
              type="button"
              className="flex min-w-0 flex-col text-left focus-visible:outline-2 focus-visible:outline-signal"
              aria-pressed={a.n === shown}
              title={settingsText(a)}
              onClick={() => onShow(a.n)}
            >
              <span className="truncate font-mono text-fg">
                {a.n}. {foundText(a)}
              </span>
              <span className="truncate text-fg-muted">{what}</span>
            </button>
            <span className="flex h-5 items-center gap-1">
              {a.generation !== generation && <span className="truncate text-fg-subtle">an earlier cell</span>}
              {a.n !== shown && attempts.length > 1 && (
                <span className="ml-auto">
                  <ToggleChip
                    checked={a.n === compared}
                    onCheckedChange={(on) => onCompare(on ? a.n : null)}
                    title={`Show attempt ${a.n} beside attempt ${shown ?? ""}`}
                  >
                    <Columns2 className="size-3" aria-hidden /> Compare
                  </ToggleChip>
                </span>
              )}
            </span>
          </div>
        );
      })}
    </div>
  );
}
