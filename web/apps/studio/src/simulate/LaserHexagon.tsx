import type { EtendueScene, SceneSpec } from "@etendue/wasm";
import { Button } from "@vitavision/ui";
import { type Playhead, usePlayhead } from "@vitavision/workbench";
import { Hexagon as HexagonIcon, X } from "lucide-react";
import { useMemo, useState } from "react";

import type { PoseSource } from "../kernel/posed";
import { clipToSquare } from "../scene/laserGeometry";
import { mm, percent } from "../units";
import { wavelengthColor } from "../scene/wavelength";
import { hexagonAt } from "./hexagon";

const SIZE = 168;

function rgb([r, g, b]: [number, number, number]): string {
  const c = (v: number) => Math.round(255 * Math.min(1, Math.max(0, v)) ** (1 / 2.2));
  return `rgb(${c(r)}, ${c(g)}, ${c(b)})`;
}

/**
 * A top-down inset of the laser hexagon at the playhead (`hexagon.ts`): each laser plane's line
 * on the target's plane, seen along the rig's axis (the cross), its stripe on the target drawn
 * bold, and how far from the axis the lines are — equal for a symmetric ring.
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
  const [open, setOpen] = useState(true);
  const hex = useMemo(() => {
    if (!poses) return null;
    const extent = (id: string) => {
      try {
        return session.targetExtent(id) ?? null;
      } catch {
        return null;
      }
    };
    return hexagonAt(scene, (id) => poses.pose(id, k), extent);
  }, [scene, session, poses, k]);
  if (!hex) return null;
  if (!open) {
    return (
      <Button
        size="sm"
        variant="ghost"
        className="absolute bottom-2 left-2 z-10 bg-surface/85"
        icon={<HexagonIcon className="size-3.5" />}
        onClick={() => setOpen(true)}
      >
        Laser hexagon
      </Button>
    );
  }
  const { metrics } = hex;
  const half = Math.max(0.005, 1.8 * Math.max(...metrics.distances));
  // Rig xy to the inset: x right, y up.
  const sx = (x: number) => ((x / half + 1) * SIZE) / 2;
  const sy = (y: number) => ((1 - y / half) * SIZE) / 2;
  return (
    <figure
      className="absolute bottom-2 left-2 z-10 rounded-panel border border-line bg-surface/90 p-1.5 text-[11px] shadow-sm"
      data-testid="laser-hexagon"
      data-lines={hex.lines.length}
      data-spread={metrics.spread.toFixed(4)}
    >
      <figcaption className="flex items-center gap-1 pb-1">
        <span className="font-medium">Laser hexagon</span>
        <span className="text-fg-muted">
          on {hex.target}, along {hex.rig}'s axis
        </span>
        <Button
          variant="ghost"
          size="sm"
          className="ml-auto"
          icon={<X className="size-3" />}
          aria-label="Hide the laser hexagon"
          onClick={() => setOpen(false)}
        />
      </figcaption>
      <svg width={SIZE} height={SIZE} role="img" aria-label="Laser lines on the target, seen along the rig axis">
        <rect x={0} y={0} width={SIZE} height={SIZE} className="fill-canvas" />
        {hex.lines.map((l) => {
          const seg = clipToSquare(l.line, half);
          const color = rgb(wavelengthColor(l.wavelength));
          return (
            <g key={l.laser}>
              {seg && (
                <line
                  x1={sx(seg[0][0])}
                  y1={sy(seg[0][1])}
                  x2={sx(seg[1][0])}
                  y2={sy(seg[1][1])}
                  stroke={color}
                  strokeOpacity={0.45}
                  strokeWidth={1}
                />
              )}
              {l.stripe && (
                <line
                  x1={sx(l.stripe[0][0])}
                  y1={sy(l.stripe[0][1])}
                  x2={sx(l.stripe[1][0])}
                  y2={sy(l.stripe[1][1])}
                  stroke={color}
                  strokeWidth={2.5}
                  strokeLinecap="round"
                />
              )}
            </g>
          );
        })}
        <g className="stroke-fg">
          <line x1={SIZE / 2 - 6} y1={SIZE / 2} x2={SIZE / 2 + 6} y2={SIZE / 2} strokeWidth={1} />
          <line x1={SIZE / 2} y1={SIZE / 2 - 6} x2={SIZE / 2} y2={SIZE / 2 + 6} strokeWidth={1} />
        </g>
      </svg>
      <div className="pt-1 font-mono text-fg-muted">
        r {mm(metrics.mean)} · spread {percent(metrics.spread, 1)} · {hex.lines.length} lines
      </div>
    </figure>
  );
}
