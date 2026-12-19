/**
 * The blur map of one camera: the total σ (px) over its image as a one-hue heat map (the
 * signal colour, opacity rising with σ, over the panel's own background so it reads in both
 * themes), the area off the target's paper dimmed, the focus line over it, and a legend with its
 * numeric ends. Hover (or click to pin, or the arrow keys) draws the kernel at that pixel
 * enlarged beside the map.
 */

import type { BlurKernel } from "@etendue/wasm";
import { type KeyboardEvent, useEffect, useMemo, useRef, useState, useSyncExternalStore } from "react";

import { tokenRgb } from "./cssColor";
import {
  fieldPixels,
  formatSigma,
  legendGradient,
  legendTicks,
  paperEdge,
  paperRange,
  pixelUnder,
  polylinePoints,
} from "./field";
import { KernelInset } from "./KernelInset";
import type { BlurView } from "./useBlurPreview";

type Ready = Extract<BlurView, { status: "ready" }>;

/** A key that changes when the theme's attributes on `<html>` do, so the ramp is read again. */
function useThemeKey(): string {
  return useSyncExternalStore(
    (notify) => {
      const observer = new MutationObserver(notify);
      observer.observe(document.documentElement, { attributes: true });
      return () => observer.disconnect();
    },
    () => `${document.documentElement.className}|${document.documentElement.dataset.theme ?? ""}`,
  );
}

export function BlurMap({
  view,
  image,
  kernelAt,
}: {
  view: Ready;
  /** The camera's image size, px. */
  image: { width: number; height: number };
  kernelAt: (u: number, v: number) => BlurKernel | null;
}) {
  const { field, sigma, range, focus } = view;
  const canvas = useRef<HTMLCanvasElement>(null);
  const box = useRef<HTMLDivElement>(null);
  const theme = useThemeKey();
  const [hover, setHover] = useState<[number, number] | null>(null);
  const [pinned, setPinned] = useState<[number, number] | null>(null);
  const rgb = tokenRgb("--color-signal");
  const edge = useMemo(() => paperEdge(field), [field]);

  useEffect(() => {
    const c = canvas.current;
    const ctx = c?.getContext("2d");
    if (!c || !ctx) return;
    const pixels = fieldPixels(field, sigma, range, tokenRgb("--color-signal"));
    c.width = field.nx;
    c.height = field.ny;
    ctx.putImageData(new ImageData(pixels, field.nx, field.ny), 0, 0);
  }, [field, sigma, range, theme]);

  const at = hover ?? pinned;
  const kernel = at ? kernelAt(at[0], at[1]) : null;

  const locate = (e: { clientX: number; clientY: number }): [number, number] | null => {
    const r = box.current?.getBoundingClientRect();
    return r ? pixelUnder(e.clientX - r.left, e.clientY - r.top, { w: r.width, h: r.height }, image) : null;
  };
  const step = (e: KeyboardEvent) => {
    const d: Record<string, [number, number]> = {
      ArrowLeft: [-1, 0],
      ArrowRight: [1, 0],
      ArrowUp: [0, -1],
      ArrowDown: [0, 1],
    };
    const move = d[e.key];
    if (!move) {
      if (e.key === "Escape") setPinned(null);
      return;
    }
    e.preventDefault();
    const from = pinned ?? [(image.width - 1) / 2, (image.height - 1) / 2];
    const s = e.shiftKey ? 8 : 40;
    setPinned([
      Math.min(image.width - 1, Math.max(0, from[0] + move[0] * s)),
      Math.min(image.height - 1, Math.max(0, from[1] + move[1] * s)),
    ]);
  };

  return (
    <div className="flex min-w-0 flex-col gap-1.5" data-testid="blur-map">
      <div
        ref={box}
        tabIndex={0}
        role="img"
        aria-label="Blur σ over the camera image. Arrow keys pick a pixel; the kernel there is shown below."
        className="relative w-full cursor-crosshair overflow-hidden rounded-sm border border-line bg-canvas focus-visible:outline-2 focus-visible:outline-signal"
        style={{ aspectRatio: `${image.width} / ${image.height}` }}
        onPointerMove={(e) => setHover(locate(e))}
        onPointerLeave={() => setHover(null)}
        onClick={(e) => {
          const p = locate(e);
          setPinned((old) => (p && old && Math.hypot(old[0] - p[0], old[1] - p[1]) < 4 ? null : p));
        }}
        onKeyDown={step}
      >
        <canvas ref={canvas} className="absolute inset-0 size-full" data-testid="blur-canvas" />
        <svg
          className="pointer-events-none absolute inset-0 size-full"
          viewBox={`-0.5 -0.5 ${image.width} ${image.height}`}
          preserveAspectRatio="none"
          aria-hidden
        >
          {edge.length > 0 && (
            <path
              d={edge
                .map(([a, b, c, d]) => `M${a.toFixed(1)} ${b.toFixed(1)}L${c.toFixed(1)} ${d.toFixed(1)}`)
                .join("")}
              stroke="var(--color-fg-muted)"
              strokeWidth={1}
              fill="none"
              vectorEffect="non-scaling-stroke"
              data-testid="blur-paper-edge"
            />
          )}
          {focus.length >= 4 && (
            <>
              <polyline
                points={polylinePoints(focus)}
                fill="none"
                stroke="var(--color-surface)"
                strokeWidth={5}
                vectorEffect="non-scaling-stroke"
              />
              <polyline
                points={polylinePoints(focus)}
                fill="none"
                stroke="var(--color-fg)"
                strokeWidth={2}
                strokeDasharray="6 4"
                vectorEffect="non-scaling-stroke"
                data-testid="blur-focus-line"
              />
            </>
          )}
          {at && (
            <circle
              cx={at[0]}
              cy={at[1]}
              r={image.width / 90}
              fill="none"
              stroke="var(--color-fg)"
              strokeWidth={2}
              vectorEffect="non-scaling-stroke"
            />
          )}
        </svg>
      </div>
      <Legend range={range} paper={paperRange(field, sigma)} rgb={rgb} focus={focus.length >= 4} />
      {kernel ? (
        <KernelInset kernel={kernel} />
      ) : (
        <p className="text-[11px] text-fg-subtle">Point at the map, or click, to see the kernel at a pixel.</p>
      )}
    </div>
  );
}

function Legend({
  range,
  paper,
  rgb,
  focus,
}: {
  range: { min: number; max: number } | null;
  paper: { min: number; max: number } | null;
  rgb: readonly [number, number, number];
  focus: boolean;
}) {
  if (range === null) return <p className="text-[11px] text-fg-muted">The camera does not see the target's plane.</p>;
  return (
    <div className="flex min-w-0 flex-col gap-0.5" data-testid="blur-legend">
      <div className="h-2.5 rounded-sm border border-line bg-canvas">
        <div className="size-full rounded-sm" style={{ background: legendGradient(rgb) }} />
      </div>
      <div className="flex justify-between font-mono text-[11px] text-fg-muted tabular-nums">
        {legendTicks(range).map((t) => (
          <span key={t.at} data-testid={t.at === 1 ? "blur-legend-max" : t.at === 0 ? "blur-legend-min" : undefined}>
            {t.label}
          </span>
        ))}
      </div>
      <p className="text-[11px] text-fg-subtle">
        σ in px over the visible plane; the target&apos;s paper is outlined
        {focus ? "; the dashed line is the focus line" : "; no focus line in view"}.
      </p>
      <p className="font-mono text-[11px] text-fg-muted tabular-nums" data-testid="blur-paper-range">
        {paper ? `on the paper: ${formatSigma(paper.min)} – ${formatSigma(paper.max)} px` : "none of the paper in view"}
      </p>
    </div>
  );
}
