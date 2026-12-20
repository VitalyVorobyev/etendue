import type { EtendueScene, SceneSpec } from "@etendue/wasm";
import { Button } from "@vitavision/ui";
import { type Playhead, usePlayhead } from "@vitavision/workbench";
import { X } from "lucide-react";
import { useEffect, useMemo } from "react";

import { rigAssembly } from "../kernel/etendue";
import type { PoseSource } from "../kernel/posed";
import { clipToSquare } from "../scene/laserGeometry";
import { deg, mm, percent } from "../units";
import { wavelengthColor } from "../scene/wavelength";
import { hexagonAt } from "./hexagon";
import { hexagonStore, useHexagon } from "./hexagonStore";

const SIZE = 168;

function rgb([r, g, b]: [number, number, number]): string {
  const c = (v: number) => Math.round(255 * Math.min(1, Math.max(0, v)) ** (1 / 2.2));
  return `rgb(${c(r)}, ${c(g)}, ${c(b)})`;
}

/**
 * A top-down inset of the laser hexagon at the playhead (`hexagon.ts`): each laser plane's line
 * on the plane across the rig's axis at the target's height, faint, seen along the axis (the
 * cross); the polygon they close around the axis, each side labelled by its camera; and the
 * kernel's numbers there (`etendue-core::assembly`, as G27.1 measures them): the inradius, the
 * sides' spread `(longest − shortest) / mean`, and the polygon centre's offset from the axis.
 * When the lines close no polygon around the axis, the inset says so instead. Closed, it is opened
 * again from the 3-D view's bar (`hexagonStore.ts`).
 */
export function LaserHexagon({
  scene,
  session,
  poses,
  playhead,
}: {
  scene: SceneSpec;
  session: EtendueScene;
  poses: PoseSource | null;
  playhead: Playhead;
}) {
  const k = usePlayhead(playhead);
  const { open } = useHexagon();
  const hex = useMemo(() => {
    if (!poses) return null;
    const extent = (id: string) => {
      try {
        return session.targetExtent(id) ?? null;
      } catch {
        return null;
      }
    };
    return hexagonAt(scene, (id) => poses.pose(id, k), extent, rigAssembly);
  }, [scene, session, poses, k]);
  const available = hex !== null;
  useEffect(() => {
    hexagonStore.set({ available });
    return () => hexagonStore.set({ available: false });
  }, [available]);
  if (!hex || !open) return null;
  const { numbers, polygon } = hex;
  const reach = polygon.ok
    ? Math.max(...polygon.vertices.map(([x, y]) => Math.hypot(x, y)))
    : Math.max(...hex.lines.map((l) => Math.abs(l.line.point[0] * l.line.dir[1] - l.line.point[1] * l.line.dir[0])));
  const half = Math.max(0.005, 1.45 * reach);
  // Rig xy to the inset: x right, y up.
  const sx = (x: number) => ((x / half + 1) * SIZE) / 2;
  const sy = (y: number) => ((1 - y / half) * SIZE) / 2;
  const c = SIZE / 2;
  return (
    <figure
      className="absolute bottom-2 left-2 z-10 rounded-panel border border-line bg-surface/90 p-1.5 text-[11px] shadow-sm"
      data-testid="laser-hexagon"
      data-lines={hex.lines.length}
      data-closed={polygon.ok}
      data-spread={numbers ? numbers.side_spread.toFixed(4) : ""}
    >
      <figcaption className="flex items-center gap-1 pb-1">
        <span className="font-medium">Laser hexagon</span>
        <span
          className="text-fg-muted"
          title="Every laser plane together: the geometric design. The lasers fire one at a time."
        >
          design view · at z {mm(hex.height_m, 0)}
        </span>
        <Button
          variant="ghost"
          size="sm"
          className="ml-auto"
          icon={<X className="size-3" />}
          aria-label="Hide the laser hexagon"
          onClick={() => hexagonStore.set({ open: false })}
        />
      </figcaption>
      <svg
        width={SIZE}
        height={SIZE}
        role="img"
        aria-label={`Laser lines across ${hex.rig}'s axis at ${hex.target}'s height, seen along the axis`}
      >
        <rect x={0} y={0} width={SIZE} height={SIZE} className="fill-surface" />
        {/* Each laser plane's whole line on the plane, faint. */}
        {hex.lines.map((l) => {
          const seg = clipToSquare(l.line, half);
          return (
            seg && (
              <line
                key={l.laser}
                x1={sx(seg[0][0])}
                y1={sy(seg[0][1])}
                x2={sx(seg[1][0])}
                y2={sy(seg[1][1])}
                stroke={rgb(wavelengthColor(l.wavelength))}
                strokeOpacity={0.45}
                strokeWidth={1}
              />
            )
          );
        })}
        {/* The polygon they close around the axis, each side labelled by its camera. */}
        {polygon.ok && (
          <g>
            <polygon
              points={polygon.vertices.map(([x, y]) => `${sx(x)},${sy(y)}`).join(" ")}
              className="fill-none stroke-fg"
              strokeWidth={1.5}
              strokeLinejoin="round"
            />
            {polygon.vertices.map(([x, y], i) => {
              const [x2, y2] = polygon.vertices[(i + 1) % polygon.vertices.length]!;
              const [mx, my] = [(x + x2) / 2, (y + y2) / 2];
              const r = Math.hypot(mx, my) || 1;
              // Just outside the side, along the axis-to-side direction.
              const out = 0.16 * half;
              const line = hex.lines[polygon.sides[i]!]!;
              return (
                <text
                  key={line.laser}
                  x={sx(mx + (mx / r) * out)}
                  y={sy(my + (my / r) * out)}
                  className="fill-fg font-mono"
                  fontSize={10}
                  textAnchor="middle"
                  dominantBaseline="central"
                >
                  {line.label}
                </text>
              );
            })}
          </g>
        )}
        <g className="stroke-signal">
          <line x1={c - 5} y1={c} x2={c + 5} y2={c} strokeWidth={1} />
          <line x1={c} y1={c - 5} x2={c} y2={c + 5} strokeWidth={1} />
        </g>
      </svg>
      {polygon.ok ? (
        <div className="max-w-[168px] pt-1 font-mono text-fg-muted" data-testid="laser-hexagon-metrics">
          {numbers ? (
            <>
              <div>inradius {mm(numbers.inradius_m)}</div>
              <div>side spread {percent(numbers.side_spread, 1)}</div>
              <div>centre off {mm(numbers.centre_offset_m)}</div>
              {numbers.worst_angle_rad !== null && <div>stripe tilt ≤ {deg(numbers.worst_angle_rad)}</div>}
            </>
          ) : (
            "the kernel did not measure this rig"
          )}
        </div>
      ) : (
        <div className="max-w-[168px] pt-1 text-warn" data-testid="laser-hexagon-open">
          {polygon.reason}
        </div>
      )}
    </figure>
  );
}
