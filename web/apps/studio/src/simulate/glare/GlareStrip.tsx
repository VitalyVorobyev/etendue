/**
 * The Reflections summary under the camera wall's bar: over every capture, the share of views
 * passing each tier of the glare criterion, and the worst view, a click on which moves the
 * timeline there.
 */

import type { Playhead } from "@vitavision/workbench";

import { ENCLOSURE_NOTE } from "../../scene/enclosure";
import { GLARE_NOTE } from "./glare";
import { useGlareState } from "./store";

const percent = (x: number) => `${Math.round(100 * x)} %`;

export function GlareStrip({ playhead, light }: { playhead: Playhead; light: boolean }) {
  const { summary, enclosure } = useGlareState();
  return (
    <div
      className="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-b border-line px-2 py-1 text-xs"
      data-testid="glare-strip"
    >
      <span className="font-medium">Reflections</span>
      {!light ? (
        <span className="text-fg-muted">The cell has no annulus or area light over a planar target.</span>
      ) : summary === null ? (
        <span className="text-fg-muted">Computing over the captures…</span>
      ) : (
        <>
          <span title="Views where the light is not mirrored in the pattern at all" data-testid="glare-dark-field">
            Dark field <span className="font-mono">{percent(summary.darkField)}</span>
          </span>
          <span
            title="Views with no mirrored edge of the light across the pattern, and a gentle veil"
            data-testid="glare-edge-free"
          >
            Edge-free <span className="font-mono">{percent(summary.edgeFree)}</span>
          </span>
          <span title="Views whose lowest contrast in view stays above the criterion" data-testid="glare-contrast">
            Contrast <span className="font-mono">{percent(summary.contrast)}</span>
          </span>
          <span className="text-fg-muted">of {summary.views} views</span>
          {summary.worst && (
            <button
              type="button"
              className="font-mono hover:text-signal"
              title="Show this capture"
              data-testid="glare-worst"
              onClick={() => playhead.set(summary.worst!.sample)}
            >
              worst {summary.worst.camera} · {summary.worst.capture} · C {summary.worst.contrast.toFixed(2)}
            </button>
          )}
        </>
      )}
      <span className="ml-auto text-[11px] text-fg-muted">
        {enclosure ? `${GLARE_NOTE}; ${ENCLOSURE_NOTE}` : GLARE_NOTE}
      </span>
    </div>
  );
}
