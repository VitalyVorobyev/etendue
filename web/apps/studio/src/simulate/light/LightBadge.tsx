/**
 * A camera's light read-out in its tile's header: the median irradiance of the target it sees,
 * and the share of it its enclosure's walls give; the parts, the veil and the print's levels in
 * its title.
 */

import { WALLS_NOTE } from "../../lighting/cellLight";
import { irradiance, percent, radiance } from "../../units";
import { useGlareState } from "../glare/store";
import { bestView, useLightFieldState, wallsShare } from "./lightField";

/**
 * What a camera's light is, for its tile: the figure (`E 38.3 W/m² · walls 100 %`) and what it
 * means; `null` where the cell has none in view. The Reflections badge carries both when it is on.
 */
export function useLightFacts(camera: string): { text: string; title: string; irradiance: number } | null {
  const { views, cell } = useLightFieldState();
  const field = bestView(views, camera);
  const view = field?.view;
  if (!field || !view || !(view.irradiance.total.median > 0)) return null;
  const e = view.irradiance;
  const share = wallsShare(field);
  const walls = cell?.state === "solved";
  const title =
    `E is the irradiance (light power per area) of ${field.target} where this camera sees it, median: ${irradiance(e.total.median)} ` +
    `(direct ${irradiance(e.direct.median)}, walls ${irradiance(e.walls.median)}, ambient ${irradiance(e.ambient)}; ` +
    `${irradiance(e.total.min)} to ${irradiance(e.total.max)}). ` +
    `Toward the camera: white ${radiance(view.white.median, 3)}, black ${radiance(view.black.median, 4)}, ` +
    `veil ${radiance(view.veil.total.median, 4)} (walls ${radiance(view.veil.walls.median, 4)}); ` +
    `contrast ${view.contrast.min.toFixed(2)} to ${view.contrast.max.toFixed(2)}.` +
    (cell?.state === "unsolved" ? " The enclosure is not solved yet: its walls are left out." : "") +
    (walls ? ` The ${WALLS_NOTE}.` : "");
  const text = `E ${irradiance(e.total.median)}${walls && share !== null ? ` · walls ${percent(share)}` : ""}`;
  return { text, title, irradiance: e.total.median };
}

/** `quiet`: the tile's header has other figures to show, and the light is left to a screen reader. */
export function LightBadge({ camera, quiet = false }: { camera: string; quiet?: boolean }) {
  const facts = useLightFacts(camera);
  const glare = useGlareState().on;
  if (!facts) return null;
  return (
    <span
      // With the Reflections badge on, the light is in its tooltip: this one is for a screen reader.
      className={glare || quiet ? "sr-only" : "font-mono text-[11px] whitespace-nowrap text-fg-muted"}
      title={facts.title}
      data-testid={`light-badge-${camera}`}
      data-irradiance={facts.irradiance}
    >
      {facts.text}
    </span>
  );
}
