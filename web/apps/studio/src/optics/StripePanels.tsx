/**
 * The stripe's radiometry in the Optics workspace (P22b): its exposure, the laser's power, the
 * surface and the target SNR to edit, and what the kernel makes of them over the window: the
 * dimmest and brightest points, saturation, and the exposure or power the target asks for.
 */

import { Button } from "@vitavision/ui";
import { Timer, Zap } from "lucide-react";

import { Fold, Rows } from "../panels/controls/Fold";
import { Row } from "../panels/controls/Library";
import { type Live, SliderRow } from "../panels/controls/SliderRow";
import type { HeadAnalysis } from "./analysis";
import type { HeadParams } from "./design";

/** A live edit of one number of the design (there is no bake to wait for). */
function live(
  params: HeadParams,
  onChange: (p: HeadParams) => void,
  set: (p: HeadParams, v: number) => HeadParams,
): Live<number> {
  return { preview: (v) => onChange(set(params, v)), commit: () => {}, cancel: () => {} };
}

const us = (s: number) => (s >= 1e-3 ? `${(s * 1e3).toFixed(2)} ms` : `${(s * 1e6).toFixed(1)} µs`);
const mw = (w: number) => `${(w * 1e3).toFixed(w >= 0.01 ? 0 : 2)} mW`;
const electrons = (e: number) => (e >= 1e4 ? `${(e / 1e3).toFixed(1)} k e⁻` : `${e.toFixed(0)} e⁻`);

/** The exposure, the laser's power, the surface and the SNR the window must reach. */
export function ExposureFold({
  params: p,
  onChange,
  analysis,
}: {
  params: HeadParams;
  onChange: (p: HeadParams) => void;
  analysis: HeadAnalysis | string;
}) {
  const summary = typeof analysis === "string" || typeof analysis.stripe === "string" ? null : analysis.stripe.summary;
  const t = summary?.exposure_for_target_s ?? null;
  const power = summary?.power_for_target_w ?? null;
  return (
    <Fold
      title="Exposure"
      summary={`${us(p.exposure_s)} · ${p.laser.power_mw === null ? "power unknown" : `${p.laser.power_mw} mW`} · SNR ≥ ${p.target_snr}`}
    >
      <Rows>
        <SliderRow
          label="exposure"
          value={p.exposure_s}
          scale={1e6}
          unit="µs"
          precision={0}
          range={[5, 5000]}
          limits={[1, 1e6]}
          step={5}
          live={live(p, onChange, (q, v) => ({ ...q, exposure_s: Math.max(1e-6, v) }))}
          testId="exposure"
        />
        <SliderRow
          label="power"
          value={p.laser.power_mw ?? 0}
          unit="mW"
          precision={1}
          range={[0.5, 500]}
          limits={[0.01, 100_000]}
          step={0.5}
          live={live(p, onChange, (q, v) => ({ ...q, laser: { ...q.laser, power_mw: Math.max(0.01, v) } }))}
          testId="laser-power"
        />
        <SliderRow
          label="surface"
          title="The surface's Lambertian reflectance at the laser's wavelength: white paper ≈ 0.8, black anodising ≈ 0.05"
          value={p.reflectance}
          precision={2}
          range={[0.01, 1]}
          limits={[0.001, 1]}
          step={0.01}
          live={live(p, onChange, (q, v) => ({ ...q, reflectance: Math.min(1, Math.max(0.001, v)) }))}
        />
        <SliderRow
          label="SNR ≥"
          title="The signal-to-noise ratio the stripe's dimmest point must reach"
          value={p.target_snr}
          precision={0}
          range={[2, 200]}
          limits={[1, 10_000]}
          step={1}
          live={live(p, onChange, (q, v) => ({ ...q, target_snr: Math.max(1, v) }))}
          testId="target-snr"
        />
      </Rows>
      <div className="flex flex-wrap gap-1.5">
        <Button
          size="sm"
          icon={<Timer className="size-3.5" />}
          disabled={t === null}
          onClick={() => t !== null && onChange({ ...p, exposure_s: t })}
          title="Set the exposure that gives the dimmest point the target SNR, at this power"
        >
          Exposure for SNR
        </Button>
        <Button
          size="sm"
          variant="ghost"
          icon={<Zap className="size-3.5" />}
          disabled={power === null}
          onClick={() => power !== null && onChange({ ...p, laser: { ...p.laser, power_mw: power * 1e3 } })}
          title="Set the laser power that gives the dimmest point the target SNR, at this exposure"
        >
          Power for SNR
        </Button>
      </div>
    </Fold>
  );
}

/** What the stripe gets over the window, and what the target SNR asks for. */
export function StripeFold({ analysis }: { analysis: HeadAnalysis }) {
  const stripe = analysis.stripe;
  if (typeof stripe === "string")
    return (
      <Fold title="Stripe" summary="no radiometry">
        <p className="text-xs text-fg-muted" data-testid="stripe-readouts">
          {stripe}
        </p>
      </Fold>
    );
  const s = stripe.summary;
  const minSnr = s.min_snr;
  const short = minSnr !== null && minSnr < s.target_snr;
  const saturates = s.saturated_share > 0;
  // One exposure cannot serve both ends when the target's exposure saturates the brightest point.
  const range =
    s.exposure_for_target_s !== null &&
    s.saturating_exposure_s !== null &&
    s.exposure_for_target_s > s.saturating_exposure_s;
  return (
    <Fold
      title="Stripe"
      summary={minSnr === null ? "no signal" : `SNR ${minSnr.toFixed(0)} – ${(s.max_snr ?? minSnr).toFixed(0)}`}
    >
      <div className="grid grid-cols-[minmax(0,1fr)_auto] gap-x-3 gap-y-1" data-testid="stripe-readouts">
        <Row label="dimmest">
          {s.min_signal_e === null ? "—" : `${electrons(s.min_signal_e)} · `}
          <span className={short ? "text-defect" : "text-normal"}>SNR {minSnr?.toFixed(1) ?? "—"}</span>
        </Row>
        <Row label="brightest">
          {s.max_signal_e === null ? "—" : `${electrons(s.max_signal_e)} · SNR ${s.max_snr?.toFixed(1) ?? "—"}`}
        </Row>
        <Row label="saturated">
          <span className={saturates ? "text-defect" : "text-normal"}>{(s.saturated_share * 100).toFixed(1)} %</span>
        </Row>
        <Row label={`SNR ${s.target_snr} needs`}>
          {s.exposure_for_target_s === null ? "—" : us(s.exposure_for_target_s)} or{" "}
          {s.power_for_target_w === null ? "—" : mw(s.power_for_target_w)}
        </Row>
        <Row label="saturates at">
          {s.saturating_exposure_s === null ? "—" : us(s.saturating_exposure_s)} or{" "}
          {s.saturating_power_w === null ? "—" : mw(s.saturating_power_w)}
        </Row>
      </div>
      {range && (
        <p className="text-xs text-defect">
          The window spans more than the sensor's range: the exposure the dimmest point needs saturates the brightest.
        </p>
      )}
    </Fold>
  );
}
