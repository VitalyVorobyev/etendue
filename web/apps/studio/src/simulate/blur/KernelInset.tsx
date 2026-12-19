/**
 * The blur kernel at one pixel, drawn enlarged: the footprint's outline (64 points, offsets from
 * the pixel), the pixel at the origin, the centroid's offset, and the covariance's principal axes
 * (as ±σ lines), with the numbers beside it.
 */

import type { BlurKernel } from "@etendue/wasm";

import { px, withUnit } from "../../units";
import { outlineReach, principalAxes } from "./field";

const SIZE = 120;

type Psf = NonNullable<BlurKernel["psf"]>;

export function KernelInset({ kernel }: { kernel: BlurKernel }) {
  const psf = kernel.psf;
  return (
    <div className="flex min-w-0 items-start gap-2" data-testid="blur-kernel">
      <div className="shrink-0">
        {psf ? <Drawing psf={psf} /> : <div className="size-[120px] rounded-sm border border-line" aria-hidden />}
      </div>
      <dl className="grid min-w-0 grid-cols-[auto_minmax(0,1fr)] gap-x-2 gap-y-0.5 font-mono text-[11px] text-fg-muted tabular-nums">
        <Row name="pixel" value={`${kernel.pixel[0].toFixed(0)}, ${kernel.pixel[1].toFixed(0)}`} />
        {psf ? <Numbers psf={psf} gaussian={kernel.gaussian_sigma_px} /> : <Row name="blur" value="no plane here" />}
      </dl>
    </div>
  );
}

function Numbers({ psf, gaussian }: { psf: Psf; gaussian: number }) {
  const axes = principalAxes(psf.covariance_px2);
  return (
    <>
      <Row name="σ total" value={px(psf.sigma_px, 2)} strong />
      <Row name="σ defocus" value={`${axes.major.toFixed(2)} × ${px(axes.minor, 2)}`} />
      <Row name="major axis" value={withUnit(axes.angleDeg, 0, "°")} />
      <Row name="σ Gaussian" value={px(gaussian, 2)} />
      <Row name="centroid" value={`${psf.centroid_px[0].toFixed(2)}, ${px(psf.centroid_px[1], 2)}`} />
      <Row name="on paper" value={psf.on_target ? "yes" : "no"} />
    </>
  );
}

function Row({ name, value, strong = false }: { name: string; value: string; strong?: boolean }) {
  return (
    <>
      <dt>{name}</dt>
      <dd className={strong ? "truncate text-fg" : "truncate"}>{value}</dd>
    </>
  );
}

function Drawing({ psf }: { psf: Psf }) {
  const reach = outlineReach(psf.outline_px, Math.hypot(...psf.centroid_px) + 0.25) * 1.15;
  const axes = principalAxes(psf.covariance_px2);
  const a = (axes.angleDeg * Math.PI) / 180;
  const [cx, cy] = psf.centroid_px;
  const d = (len: number, ang: number) => [Math.cos(ang) * len, Math.sin(ang) * len] as const;
  const [mx, my] = d(axes.major, a);
  const [nx, ny] = d(axes.minor, a + Math.PI / 2);
  const stroke = reach / 60;
  return (
    <svg
      width={SIZE}
      height={SIZE}
      viewBox={`${-reach} ${-reach} ${2 * reach} ${2 * reach}`}
      className="rounded-sm border border-line bg-canvas"
      role="img"
      aria-label={`The blur kernel's footprint, σ ${px(psf.sigma_px, 2)}`}
    >
      <polygon
        points={psf.outline_px.map(([x, y]) => `${x},${y}`).join(" ")}
        fill="var(--color-signal)"
        fillOpacity={0.25}
        stroke="var(--color-signal)"
        strokeWidth={stroke}
        data-testid="blur-kernel-outline"
      />
      {/* The pixel at the origin: a cross. */}
      <path
        d={`M${-reach / 12} 0H${reach / 12}M0 ${-reach / 12}V${reach / 12}`}
        stroke="var(--color-fg-muted)"
        strokeWidth={stroke}
      />
      {/* The principal axes about the centroid, ±σ. */}
      <g stroke="var(--color-fg)" strokeWidth={stroke}>
        <line x1={cx - mx} y1={cy - my} x2={cx + mx} y2={cy + my} />
        <line x1={cx - nx} y1={cy - ny} x2={cx + nx} y2={cy + ny} strokeDasharray={`${stroke * 3} ${stroke * 2}`} />
      </g>
      <circle
        cx={cx}
        cy={cy}
        r={reach / 24}
        fill="var(--color-fg)"
        stroke="var(--color-surface)"
        strokeWidth={stroke / 2}
      />
    </svg>
  );
}
