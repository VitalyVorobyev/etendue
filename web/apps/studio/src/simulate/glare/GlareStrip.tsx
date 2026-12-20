/**
 * The Reflections summary in the controls panel's Results: over every capture, the share of views
 * passing each tier of the glare criterion, and the worst view, a click on which moves the
 * timeline there. Two lines; what the criterion leaves out behind a hint.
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
  return (
    <div className="flex min-w-0 flex-col gap-0.5 text-[11px]" data-testid="glare-strip">
      <div className="flex min-w-0 flex-wrap items-center gap-x-2 whitespace-nowrap">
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
            <span title="Views where the light is not mirrored in the pattern at all" data-testid="glare-dark-field">
              dark field <span className="font-mono tabular-nums">{percent(summary.darkField)}</span>
            </span>
            <span
              title="Views with no mirrored edge of the light across the pattern, and a gentle veil"
              data-testid="glare-edge-free"
            >
              edge-free <span className="font-mono tabular-nums">{percent(summary.edgeFree)}</span>
            </span>
            <span title="Views whose lowest contrast in view stays above the criterion" data-testid="glare-contrast">
              contrast <span className="font-mono tabular-nums">{percent(summary.contrast)}</span>
            </span>
          </>
        )}
      </div>
      <div className="flex min-w-0 items-center gap-x-2 text-fg-muted">
        {light && summary !== null && (
          <>
            <span className="shrink-0">of {summary.views} views</span>
            {summary.worst && (
              <button
                type="button"
                className="min-w-0 truncate font-mono hover:text-signal"
                title="Show this capture"
                data-testid="glare-worst"
                onClick={() => playhead.set(summary.worst!.sample)}
              >
                worst {summary.worst.camera} · {summary.worst.capture} · C {summary.worst.contrast.toFixed(2)}
              </button>
            )}
          </>
        )}
        <span className="ml-auto flex shrink-0 items-center">
          <InfoHint label="About the reflections criterion">{GLARE_NOTE}</InfoHint>
        </span>
        <span className="sr-only">{GLARE_NOTE}</span>
      </div>
      {walls === "unsolved" && (
        <div className="text-warn" data-testid="glare-enclosure-note">
          {ENCLOSURE_NOTE}
        </div>
      )}
      {walls === "solved" && (
        <div className="text-fg-muted" data-testid="glare-walls-note">
          Contrast with the {WALLS_NOTE}
        </div>
      )}
    </div>
  );
}
