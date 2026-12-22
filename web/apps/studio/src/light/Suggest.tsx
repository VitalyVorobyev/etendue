/** The search for a better light: what it may use, its progress, and its suggestions to apply. */

import { Button, Callout, Disclosure, NumberInput, ProgressBar } from "@vitavision/ui";
import { Lightbulb, Square } from "lucide-react";

import type { Studio } from "../state/studio";
import { fromMm, percent, toMm, withUnit } from "../units";
import { type CellRequest, type Score, type Suggestion, describe, sameRequest } from "./predict";
import { predictStore, startSearch, stopSearch, usePredict } from "./predictStore";

const points = (from: Score, to: Score): string => {
  const d = (to.share - from.share) * 100;
  return `${d < 0 ? "−" : "+"}${Math.abs(d).toFixed(1)}`;
};

function Options() {
  const { options } = usePredict();
  const set = (change: Partial<typeof options>) => predictStore.set({ options: { ...options, ...change } });
  return (
    <Disclosure summary="What it may use" defaultOpen={false}>
      <div className="grid grid-cols-3 gap-1.5 text-[11px] text-fg-muted">
        <label className="flex min-w-0 flex-col gap-0.5">
          Lights, at most
          <NumberInput
            aria-label="Lights, at most"
            value={options.max_lights}
            min={1}
            max={6}
            step={1}
            onValueChange={(v) => v !== null && set({ max_lights: Math.round(v) })}
          />
        </label>
        <label className="flex min-w-0 flex-col gap-0.5" title="No light comes closer to the rig's axis than this.">
          Clear radius, mm
          <NumberInput
            aria-label="Clear radius about the rig, mm"
            value={toMm(options.clear_radius_m)}
            min={0}
            step={10}
            onValueChange={(v) => v !== null && set({ clear_radius_m: fromMm(v) })}
          />
        </label>
        <label
          className="flex min-w-0 flex-col gap-0.5"
          title="All lights together, as light. Empty: what the cell has now, or 21 W if that is more."
        >
          Power, W
          <NumberInput
            aria-label="Power of all lights, W"
            value={options.max_power_w}
            min={0.5}
            step={1}
            onValueChange={(v) => set({ max_power_w: v })}
          />
        </label>
      </div>
    </Disclosure>
  );
}

function Row({ k, s, present, onApply }: { k: number; s: Suggestion; present: Score; onApply: (() => void) | null }) {
  const outside = s.score.outside_validated;
  return (
    <li className="flex min-w-0 flex-col gap-0.5 rounded border border-line bg-surface p-1.5" data-testid="suggestion">
      <div className="flex min-w-0 items-center gap-2">
        <span className="font-mono text-[13px] font-semibold tabular-nums">{percent(s.score.share, 1)}</span>
        <span className="min-w-0 truncate text-[11px] text-fg-muted">
          {points(present, s.score)} points, noise {withUnit(s.score.noise_px, 3, "px")}
        </span>
        <span className="ml-auto shrink-0">
          <Button size="sm" variant="secondary" disabled={onApply === null} onClick={() => onApply?.()}>
            Apply
          </Button>
        </span>
      </div>
      <ul className="text-[11px]">
        {s.lights.map((l) => (
          <li key={l.id}>{describe(l)}</li>
        ))}
      </ul>
      {present.veil_step_views !== s.score.veil_step_views && (
        <p className="text-[11px] text-fg-muted">
          A mirrored light&apos;s edge across a marker in {s.score.veil_step_views} of {s.score.views} views, now in{" "}
          {present.veil_step_views}.
        </p>
      )}
      <p className="text-[11px] text-fg-muted">
        With lights 1 cm off and 10 % brighter or darker: {percent(s.share_range[0], 1)} to{" "}
        {percent(s.share_range[1], 1)}.
      </p>
      {outside.length > 0 && (
        <p className="text-[11px] text-warning" title={outside.join("; ")} data-testid={`suggestion-outside-${k}`}>
          Not checked against renders: render it before you trust it.
        </p>
      )}
    </li>
  );
}

export function Suggest({ request, studio }: { request: CellRequest | null; studio: Studio }) {
  const { search, found, searchError } = usePredict();
  // A suggestion is for the cell it was made of, whatever its lights are now.
  const fits = found !== null && sameRequest(found.request, request, true);
  const result = found?.result ?? null;
  const better = result?.suggestions.filter((s) => s.better) ?? [];
  const progress = search?.progress;
  return (
    <div className="flex min-w-0 flex-col gap-1.5 border-t border-line pt-2" data-testid="suggest">
      <div className="flex items-center gap-2">
        {search ? (
          <>
            <ProgressBar
              className="min-w-0 flex-1"
              aria-label="Light set-ups tried"
              fraction={progress ? Math.min(progress.tried / progress.planned, 1) : 0}
            />
            <Button size="sm" variant="secondary" onClick={stopSearch}>
              <Square className="size-3" /> Stop
            </Button>
          </>
        ) : (
          <Button
            size="sm"
            variant="secondary"
            disabled={request === null}
            onClick={() => request && void startSearch(request)}
          >
            <Lightbulb className="size-3.5" /> Suggest lighting
          </Button>
        )}
      </div>
      {!search && <Options />}
      {searchError && (
        <Callout tone="warning" title="No lighting can be suggested">
          {searchError}
        </Callout>
      )}
      {result && better.length === 0 && (
        <p className="text-[11px]" data-testid="suggest-nothing">
          No clearly better light was found among {result.tried}. What limits the detection here is probably not the
          light: look at the blur and at how obliquely the target is seen.
        </p>
      )}
      {result && better.length > 0 && (
        <ul className="flex min-w-0 flex-col gap-1.5">
          {better.map((s, k) => (
            <Row
              key={JSON.stringify(s.lights)}
              k={k}
              s={s}
              present={result.present}
              onApply={
                fits
                  ? () =>
                      void studio.edit("suggested lighting", (d) => ({
                        ...d,
                        scene: { ...d.scene, lights: s.lights },
                      }))
                  : null
              }
            />
          ))}
        </ul>
      )}
      {result && better.length > 0 && !fits && (
        <p className="text-[11px] text-fg-muted">The cell changed since: search again.</p>
      )}
    </div>
  );
}
