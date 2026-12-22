/** Where the light falls on the target at one capture: its irradiance over the print, as one looks at it. */

import type { LightMap } from "./predict";
import { irradiance, percent } from "../units";

/** A share of the brightest spot's light as a screen shows it, in either theme (sRGB, gamma 2.2). */
function grey(share: number): string {
  const v = Math.round(255 * share ** (1 / 2.2));
  return `rgb(${v}, ${v}, ${v})`;
}

export function LightMapView({ map }: { map: LightMap }) {
  const [nx, ny] = map.size;
  const most = Math.max(...map.irradiance);
  const least = Math.min(...map.irradiance);
  if (!(most > 0)) return <p className="text-[11px] text-fg-muted">No light falls on the target at this capture.</p>;
  return (
    <figure className="flex min-w-0 flex-col gap-1" data-testid="light-map">
      <svg
        viewBox={`0 0 ${map.extent_m[0]} ${map.extent_m[1]}`}
        className="max-h-44 w-full rounded border border-line"
        role="img"
        aria-label={`Light on the target: ${irradiance(least)} to ${irradiance(most)}`}
        shapeRendering="crispEdges"
      >
        {map.irradiance.map((e, i) => {
          const [w, h] = [map.extent_m[0] / nx, map.extent_m[1] / ny];
          const [x, y] = [(i % nx) * w, Math.floor(i / nx) * h];
          return (
            // The cells of a fixed grid: their place is their identity.
            // oxlint-disable-next-line react/no-array-index-key
            <rect key={i} x={x} y={y} width={w} height={h} fill={grey(e / most)}>
              <title>{`${irradiance(e)}, ${percent(e / most, 0)} of the most`}</title>
            </rect>
          );
        })}
      </svg>
      <figcaption className="text-[11px] text-fg-muted">
        {irradiance(least)} to {irradiance(most)}: the darkest spot gets {percent(least / most, 0)} of the brightest
        one&apos;s light. White is the brightest spot, black is no light; the print&apos;s top is up.
      </figcaption>
    </figure>
  );
}
