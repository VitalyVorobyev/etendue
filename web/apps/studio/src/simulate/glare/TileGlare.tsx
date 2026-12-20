/**
 * The Reflections overlay on a camera's tile: the part of the image under the light's mirrored
 * veil, shaded by how much of the white the veil is, and in the tile's header the camera's
 * colour (as its footprint in the 3-D view) and the lowest contrast left in view.
 */

import { useMemo } from "react";

import { useLightFacts } from "../light/LightBadge";
import { cameraHue, veilRuns } from "./glare";
import { useCameraGlare, useGlareState } from "./store";

/** The veiled part of `camera`'s image, over an image of `width × height` pixels. */
export function VeilShade({ camera, width, height }: { camera: string; width: number; height: number }) {
  const view = useCameraGlare(camera);
  const grid = view?.glare.grid;
  const runs = useMemo(() => (grid ? veilRuns(grid, width, height) : []), [grid, width, height]);
  if (runs.length === 0) return null;
  return (
    <svg
      className="pointer-events-none absolute inset-0 h-full w-full"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      data-testid={`veil-${camera}`}
      aria-hidden
    >
      {runs.map((r) => (
        <rect
          key={`${r.x},${r.y}`}
          x={r.x}
          y={r.y}
          width={r.width}
          height={r.height}
          fill="var(--color-warn)"
          fillOpacity={0.08 + 0.5 * r.level}
        />
      ))}
    </svg>
  );
}

/** The camera's colour and its lowest contrast in view, for the tile's header. */
export function GlareBadge({ camera }: { camera: string }) {
  const { cameras } = useGlareState();
  const view = useCameraGlare(camera);
  const light = useLightFacts(camera);
  if (!view) return null;
  const { glare } = view;
  const contrast = glare.contrast_min;
  const fails = !glare.tiers.contrast;
  return (
    <span
      className="flex items-center gap-1 font-mono text-[11px]"
      data-testid={`glare-badge-${camera}`}
      data-contrast={contrast ?? undefined}
      title={
        contrast === null
          ? "The camera does not see the pattern"
          : `Glare. C is the lowest contrast of the pattern in view, ${contrast.toFixed(2)} (unveiled ${glare.contrast_unveiled.toFixed(2)}); ` +
            `${Math.round(100 * glare.veiled_fraction)} % of the pattern veiled; ` +
            `footprint ${Math.round(100 * glare.overlap_fraction)} % on the light. The dot is the camera's colour in the 3-D view.` +
            (light ? `\n${light.text}: ${light.title}` : "")
      }
    >
      <span
        className="inline-block size-2 rounded-full"
        style={{ background: cameraHue(cameras.indexOf(camera), cameras.length) }}
      />
      {contrast !== null && <span className={fails ? "text-defect" : "text-fg-muted"}>C {contrast.toFixed(2)}</span>}
    </span>
  );
}
