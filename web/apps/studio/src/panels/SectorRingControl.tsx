/**
 * Interactive 16-sector illumination controller for `calib-light` 405 nm PTFE Indirect Annular
 * stations: shows which LED sectors are active on the ring, lets the user toggle individual
 * sectors or switch presets (`Uniform`, `Shot A`, `Shot B`), and adjusts emitted power live.
 */

import { SegmentedControl } from "@vitavision/ui";
import { Rows } from "./controls/Fold";
import { type Live, SliderRow } from "./controls/SliderRow";

export const SHOT_A = [1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0];
export const SHOT_B = [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1];
const UNIFORM = Array.from({ length: 16 }, () => 1);
const SECTORS = Array.from({ length: 16 }, (_, index) => ({ id: `led-sector-${index}`, index }));

function matchesPattern(a: readonly number[] | undefined, b: readonly number[]): boolean {
  if (!a || a.length !== b.length) return false;
  return b.every((v, i) => Math.abs((a[i] ?? 0) - v) < 1e-6);
}

export function SectorRingControl({
  weights,
  powerW,
  powerLive,
  onWeightsChange,
}: {
  weights: readonly number[] | undefined;
  powerW: number;
  powerLive: Live<number> | null;
  onWeightsChange: ((next: number[] | undefined) => void) | null;
}) {
  const active = weights && weights.length > 0 ? weights : UNIFORM;
  const preset = !weights
    ? "uniform"
    : matchesPattern(weights, SHOT_A)
      ? "shot_a"
      : matchesPattern(weights, SHOT_B)
        ? "shot_b"
        : "custom";
  const lit = powerW > 0;
  const n = active.length;

  const cx = 44;
  const cy = 44;
  const rIn = 18;
  const rOut = 38;

  const toggleSector = (idx: number) => {
    if (!onWeightsChange) return;
    const next = active.map((w, i) => (i === idx ? (w > 0 ? 0 : 1) : w > 0 ? 1 : 0));
    onWeightsChange(next.every((w) => w > 0) ? undefined : next);
  };

  return (
    <div className="space-y-2">
      <div className="flex items-center gap-3">
        <svg
          width={88}
          height={88}
          viewBox="0 0 88 88"
          className="shrink-0"
          role="group"
          aria-label="16-sector LED ring"
        >
          <circle cx={cx} cy={cy} r={rOut + 3} className="fill-surface-raised stroke-line" strokeWidth={1} />
          {SECTORS.map(({ id, index: i }) => {
            const w = active[i] ?? 0;
            const a0 = ((i + 0.08) * 2 * Math.PI) / n - Math.PI / 2;
            const a1 = ((i + 0.92) * 2 * Math.PI) / n - Math.PI / 2;
            const x0 = cx + rOut * Math.cos(a0);
            const y0 = cy + rOut * Math.sin(a0);
            const x1 = cx + rOut * Math.cos(a1);
            const y1 = cy + rOut * Math.sin(a1);
            const x2 = cx + rIn * Math.cos(a1);
            const y2 = cy + rIn * Math.sin(a1);
            const x3 = cx + rIn * Math.cos(a0);
            const y3 = cy + rIn * Math.sin(a0);
            const d = `M${x0.toFixed(2)},${y0.toFixed(2)} A${rOut},${rOut} 0 0,1 ${x1.toFixed(2)},${y1.toFixed(2)} L${x2.toFixed(2)},${y2.toFixed(2)} A${rIn},${rIn} 0 0,0 ${x3.toFixed(2)},${y3.toFixed(2)} Z`;
            const on = lit && w > 0;
            return (
              <path
                key={id}
                d={d}
                className={
                  on
                    ? "cursor-pointer fill-signal stroke-surface transition-opacity hover:opacity-85"
                    : "cursor-pointer fill-canvas stroke-line transition-opacity hover:opacity-80"
                }
                strokeWidth={0.75}
                onClick={() => toggleSector(i)}
              >
                <title>{`Sector ${i + 1}: ${on ? "ON" : "OFF"} (click to toggle)`}</title>
              </path>
            );
          })}
          <circle cx={cx} cy={cy} r={rIn - 3} className="fill-canvas stroke-line" strokeWidth={1} />
          <text x={cx} y={cy + 3} textAnchor="middle" className="fill-fg-muted font-mono text-[9px]">
            {active.filter((w) => w > 0).length}/{n}
          </text>
        </svg>

        <div className="min-w-0 flex-1 space-y-1.5">
          {onWeightsChange && (
            <SegmentedControl
              aria-label="Illumination sector pattern"
              size="sm"
              value={preset === "custom" ? "" : preset}
              options={[
                { value: "uniform", label: "Uniform" },
                { value: "shot_a", label: "Shot A" },
                { value: "shot_b", label: "Shot B" },
              ]}
              onValueChange={(nextShot) =>
                onWeightsChange(nextShot === "uniform" ? undefined : nextShot === "shot_a" ? SHOT_A : SHOT_B)
              }
            />
          )}
          <p className="text-[11px] leading-snug text-fg-muted">
            Click ring wedges to toggle individual 405 nm sectors or compare dual-shot pairs.
          </p>
        </div>
      </div>

      <Rows>
        <SliderRow
          label="power"
          value={powerW}
          unit="W"
          precision={1}
          range={[0, 50]}
          limits={[0, 1e6]}
          step={0.5}
          live={powerLive}
        />
      </Rows>
    </div>
  );
}
