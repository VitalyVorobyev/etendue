/**
 * A camera's light read-out in its tile's header: the median irradiance of the target it sees,
 * and the share of it its enclosure's walls give; the parts, the veil and the print's levels in
 * its title.
 */

import { WALLS_NOTE } from "../../lighting/cellLight";
import { irradiance, percent, radiance } from "../../units";
import { bestView, useLightFieldState, wallsShare } from "./lightField";

export function LightBadge({ camera }: { camera: string }) {
  const { views, cell } = useLightFieldState();
  const field = bestView(views, camera);
  const view = field?.view;
  if (!field || !view || !(view.irradiance.total.median > 0)) return null;
  const e = view.irradiance;
  const share = wallsShare(field);
  const walls = cell?.state === "solved";
  const title =
    `Irradiance of ${field.target} in view, median: ${irradiance(e.total.median)} ` +
    `(direct ${irradiance(e.direct.median)}, walls ${irradiance(e.walls.median)}, ambient ${irradiance(e.ambient)}; ` +
    `${irradiance(e.total.min)} to ${irradiance(e.total.max)}). ` +
    `Toward the camera: white ${radiance(view.white.median, 3)}, black ${radiance(view.black.median, 4)}, ` +
    `veil ${radiance(view.veil.total.median, 4)} (walls ${radiance(view.veil.walls.median, 4)}); ` +
    `contrast ${view.contrast.min.toFixed(2)} to ${view.contrast.max.toFixed(2)}.` +
    (cell?.state === "unsolved" ? " The enclosure is not solved yet: its walls are left out." : "") +
    (walls ? ` The ${WALLS_NOTE}.` : "");
  return (
    <span
      className="font-mono text-[11px] whitespace-nowrap text-fg-muted"
      title={title}
      data-testid={`light-badge-${camera}`}
      data-irradiance={e.total.median}
    >
      E {irradiance(e.total.median)}
      {walls && share !== null && <> · walls {percent(share)}</>}
    </span>
  );
}
