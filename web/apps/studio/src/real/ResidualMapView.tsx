/**
 * Residual maps: each camera's image cut into the grid the whiteness is scored on, with each
 * bin's mean residual (projected − observed) as an arrow, real beside twin, both drawn to one
 * scale. The twin's arrows are what white noise leaves after the fit; real arrows that line up
 * across the image are a model error (a radial pattern: the lens; a tilt: the target or the
 * sensor).
 */

import { useMemo } from "react";

import type { ResidualMap } from "../kernel/real";
import { residualPx } from "../units";
import { arrows, longest } from "./compare";

/** The image's width in the drawing, in SVG units. */
const WIDTH = 320;

function Side({ map, side, scale }: { map: ResidualMap; side: "real" | "twin"; scale: number }) {
  const [w, h] = map.size;
  const k = WIDTH / w;
  const height = h * k;
  const [cols, rows] = map.grid;
  const list = useMemo(() => arrows(map, side), [map, side]);
  return (
    <figure className="flex flex-col gap-1" data-testid={`map-${side}`} data-camera={map.camera}>
      <svg
        viewBox={`0 0 ${WIDTH} ${height}`}
        className="w-full max-w-[20rem] rounded-sm border border-line bg-canvas"
        role="img"
        aria-label={`${side === "real" ? "Real" : "Twin"} residual map, ${map.camera}`}
      >
        {Array.from({ length: cols - 1 }, (_, i) => (
          <line
            key={`c${i}`}
            x1={((i + 1) * WIDTH) / cols}
            x2={((i + 1) * WIDTH) / cols}
            y1={0}
            y2={height}
            className="stroke-line"
            strokeWidth={0.5}
          />
        ))}
        {Array.from({ length: rows - 1 }, (_, i) => (
          <line
            key={`r${i}`}
            y1={((i + 1) * height) / rows}
            y2={((i + 1) * height) / rows}
            x1={0}
            x2={WIDTH}
            className="stroke-line"
            strokeWidth={0.5}
          />
        ))}
        {list.map((a) => {
          const [x, y] = [a.x * k, a.y * k];
          return (
            <g key={`${a.x},${a.y}`}>
              <circle cx={x} cy={y} r={1.5} className="fill-fg-muted" />
              <line
                x1={x}
                y1={y}
                x2={x + a.du * scale}
                y2={y + a.dv * scale}
                className={side === "real" ? "stroke-signal" : "stroke-fg-muted"}
                strokeWidth={1.5}
                strokeLinecap="round"
              />
            </g>
          );
        })}
      </svg>
      <figcaption className="text-xs text-fg-muted">{side === "real" ? "real" : "twin"}</figcaption>
    </figure>
  );
}

export function ResidualMaps({ maps }: { maps: readonly ResidualMap[] }) {
  return (
    <div className="flex min-w-0 flex-col gap-4" data-testid="real-maps">
      <p className="text-xs text-fg-muted">
        Each bin's mean residual (projected − observed) as an arrow from its centre, real beside twin. Both sides of a
        camera are drawn to one scale: the longest arrow is a fifth of the image's width.
      </p>
      {maps.map((m) => {
        const max = longest(m);
        // The longest arrow spans a fifth of the drawing.
        const scale = max > 0 ? WIDTH / 5 / max : 0;
        return (
          <section key={m.camera} aria-label={`Residual map, ${m.camera}`} className="flex flex-col gap-2">
            <h3 className="text-xs font-medium">
              {m.camera} <span className="font-normal text-fg-muted">· longest mean residual {residualPx(max)}</span>
            </h3>
            <div className="grid grid-cols-2 gap-3">
              <Side map={m} side="real" scale={scale} />
              <Side map={m} side="twin" scale={scale} />
            </div>
          </section>
        );
      })}
    </div>
  );
}
