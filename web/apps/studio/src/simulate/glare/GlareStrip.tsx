/**
 * The Reflections summary in the controls panel's Results: over every capture, the share of views
 * whose contrast holds, and the worst view, a click on which moves the timeline there. One line;
 * the three tiers' shares and what the criterion leaves out are behind its hint.
 */

import { InfoHint } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";

import { WALLS_NOTE } from "../../lighting/cellLight";
import { ENCLOSURE_NOTE } from "../../scene/enclosure";
import { GLARE_NOTE } from "./glare";
import { useGlareState } from "./store";

const percent = (x: number) => `${Math.round(100 * x)} %`;

export function GlareStrip({ playhead, light }: { playhead: Playhead; light: boolean }) {
  const { summary, walls } = useGlareState();
  const ready = light && summary !== null;
  // What the line leaves out: each tier's share and the criterion's limits. The test ids sit on the
  // screen-reader copy, which is always in the page; the hint shows the same words on demand.
  const details = ready && (
    <>
      <span className="block" title="Views where the light is not mirrored in the pattern at all">
        <span className="font-medium">Dark field</span>{" "}
        <span className="font-mono tabular-nums">{percent(summary.darkField)}</span> of views: the light is not mirrored
        in the pattern at all.
      </span>
      <span className="block">
        <span className="font-medium">Edge-free</span>{" "}
        <span className="font-mono tabular-nums">{percent(summary.edgeFree)}</span> of views: no mirrored edge of the
        light across the pattern, and a gentle veil.
      </span>
      <span className="block">
        <span className="font-medium">Contrast</span>{" "}
        <span className="font-mono tabular-nums">{percent(summary.contrast)}</span> of views: the lowest contrast in
        view stays above the criterion.
      </span>
    </>
  );
  return (
    <div className="flex min-w-0 flex-col gap-0.5 text-[11px]" data-testid="glare-strip">
      <div className="flex min-w-0 items-center gap-x-2 whitespace-nowrap">
        <span className="font-medium text-fg">Reflections</span>
        {!light ? (
          <span
            className="min-w-0 truncate text-fg-muted"
            title="The cell has no annulus or area light over a planar target."
          >
            No annulus or area light over a planar target.
          </span>
        ) : summary === null ? (
          <span className="text-fg-muted">Computing over the captures…</span>
        ) : (
          <>
            <span
              className="shrink-0"
              title="Share of the captures, over every camera, where the lowest contrast of the pattern in view stays above the criterion"
              data-testid="glare-verdict"
            >
              contrast holds in <span className="font-mono tabular-nums">{percent(summary.contrast)}</span> of{" "}
              {summary.views} views
            </span>
            {summary.worst && (
              <button
                type="button"
                className="min-w-0 truncate font-mono text-fg-muted hover:text-signal"
                title="The view with the lowest contrast: show this capture"
                data-testid="glare-worst"
                onClick={() => playhead.set(summary.worst!.sample)}
              >
                worst {summary.worst.camera} · {summary.worst.capture} · C {summary.worst.contrast.toFixed(2)}
              </button>
            )}
          </>
        )}
        <span className="ml-auto flex shrink-0 items-center">
          <InfoHint label="About the reflections criterion">
            <span className="flex flex-col gap-1">
              {details}
              <span>{GLARE_NOTE}</span>
              {walls === "solved" && <span>Contrast with the {WALLS_NOTE}</span>}
            </span>
          </InfoHint>
        </span>
      </div>
      {/* The same words for a screen reader and for tests, which have no hover. */}
      <div className="sr-only">
        {ready && (
          <>
            <span data-testid="glare-dark-field">dark field {percent(summary.darkField)}</span>
            <span data-testid="glare-edge-free">edge-free {percent(summary.edgeFree)}</span>
            <span data-testid="glare-contrast">contrast {percent(summary.contrast)}</span>
          </>
        )}
        {GLARE_NOTE}
        {walls === "solved" && <span data-testid="glare-walls-note">Contrast with the {WALLS_NOTE}</span>}
      </div>
      {walls === "unsolved" && (
        <div className="text-warn" data-testid="glare-enclosure-note">
          {ENCLOSURE_NOTE}
        </div>
      )}
    </div>
  );
}
