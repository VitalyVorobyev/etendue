/**
 * What a calibration observes and how the studio previews it: exact, with controlled noise, or
 * (after a render) the detector's; the noise form in display units, and its fields as the
 * controls panel lays them out (rows of the caller's `Rows`, two fields a row).
 */

import { NumberInput, SegmentedControl } from "@vitavision/ui";

import type { ObservationNoise } from "../kernel/native";
import { RowLabel } from "../panels/controls/Fold";
import { DEG } from "../units";

export type Source = "exact" | "noisy" | "detected";

/** The noise form, in display units (degrees and millimetres for the robot). */
export interface NoiseForm {
  pixel: number;
  outliers: number;
  outlierSigma: number;
  dropouts: number;
  laser: number;
  robotDeg: number;
  robotMm: number;
  seed: number;
  trials: number;
}

/** What the panel calibrates from; the studio keeps it so the views can preview it. */
export interface CalibrateForm {
  source: Source;
  noise: NoiseForm;
}

const NOISE: NoiseForm = {
  pixel: 0.5,
  outliers: 0,
  outlierSigma: 20,
  dropouts: 0,
  laser: 0.2,
  robotDeg: 0,
  robotMm: 0,
  seed: 1,
  trials: 1,
};

export const CALIBRATE_FORM: CalibrateForm = { source: "exact", noise: NOISE };

export function noiseOf(f: NoiseForm): ObservationNoise {
  return {
    pixel_sigma_px: f.pixel,
    outlier_fraction: f.outliers / 100,
    outlier_sigma_px: f.outlierSigma,
    dropout_fraction: f.dropouts / 100,
    laser_sigma_px: f.laser,
    robot_rot_sigma_rad: f.robotDeg / DEG,
    robot_trans_sigma_m: f.robotMm / 1000,
    seed: f.seed,
  };
}

/**
 * Where the observations come from: exact, with noise, or (after a render) the detector's. A row
 * of the caller's `Rows`.
 */
export function SourceControl({
  value,
  onChange,
  detected,
}: {
  value: Source;
  onChange: (source: Source) => void;
  /** Offer the detector's observations. */
  detected: boolean;
}) {
  return (
    <>
      <RowLabel title="Observations">Observe</RowLabel>
      <span className="min-w-0">
        <SegmentedControl
          aria-label="Observations"
          value={value}
          options={[
            { value: "exact", label: "Exact" },
            { value: "noisy", label: "With noise" },
            ...(detected ? [{ value: "detected", label: "Detected" }] : []),
          ]}
          onValueChange={(v) => (v === "exact" || v === "noisy" || v === "detected") && onChange(v)}
        />
      </span>
    </>
  );
}

/** One field of the noise form: a short label (the full name on hover and as the field's name) and the value in its unit. */
function NoiseField({
  label,
  short = label,
  value,
  onChange,
  unit,
  step,
  min,
  disabled,
}: {
  label: string;
  short?: string;
  value: number;
  onChange: (v: number) => void;
  unit: string;
  step: number;
  min: number;
  disabled: boolean;
}) {
  return (
    <label className="flex min-w-0 items-center gap-1.5">
      <span className="w-[4.25rem] shrink-0 truncate text-[11px] text-fg-muted" title={label}>
        {short}
      </span>
      <span className="min-w-0 flex-1">
        <NumberInput
          aria-label={label}
          value={value}
          min={min}
          step={step}
          unit={unit}
          onValueChange={onChange}
          disabled={disabled}
          className="h-6 text-xs tabular-nums"
        />
      </span>
    </label>
  );
}

/** The noise form, two fields a row; `trials` adds the number of trials. */
export function NoiseFields({
  noise,
  onChange,
  lasers,
  trials,
  disabled = false,
}: {
  noise: NoiseForm;
  onChange: (noise: NoiseForm) => void;
  lasers: boolean;
  trials: boolean;
  disabled?: boolean;
}) {
  const set = (patch: Partial<NoiseForm>) => onChange({ ...noise, ...patch });
  const f = { disabled, min: 0, step: 0.1 };
  return (
    <div className="grid grid-cols-2 gap-x-3 gap-y-1" data-testid="noise-form">
      <NoiseField {...f} label="Pixel σ" value={noise.pixel} onChange={(v) => set({ pixel: v })} unit="px" />
      <NoiseField
        {...f}
        label="Outliers"
        value={noise.outliers}
        onChange={(v) => set({ outliers: Math.min(100, v) })}
        unit="%"
        step={1}
      />
      <NoiseField
        {...f}
        label="Outlier σ"
        value={noise.outlierSigma}
        onChange={(v) => set({ outlierSigma: v })}
        unit="px"
        step={1}
      />
      <NoiseField
        {...f}
        label="Dropouts"
        value={noise.dropouts}
        onChange={(v) => set({ dropouts: Math.min(100, v) })}
        unit="%"
        step={1}
      />
      {lasers && (
        <NoiseField {...f} label="Laser σ" value={noise.laser} onChange={(v) => set({ laser: v })} unit="px" />
      )}
      <NoiseField
        {...f}
        label="Robot rotation σ"
        short="Robot rot σ"
        value={noise.robotDeg}
        onChange={(v) => set({ robotDeg: v })}
        unit="°"
        step={0.01}
      />
      <NoiseField
        {...f}
        label="Robot translation σ"
        short="Robot pos σ"
        value={noise.robotMm}
        onChange={(v) => set({ robotMm: v })}
        unit="mm"
        step={0.01}
      />
      <NoiseField
        {...f}
        label="Seed"
        value={noise.seed}
        onChange={(v) => set({ seed: Math.round(v) })}
        unit=""
        step={1}
      />
      {trials && (
        <NoiseField
          {...f}
          label="Trials"
          value={noise.trials}
          onChange={(v) => set({ trials: Math.max(1, Math.round(v)) })}
          unit=""
          step={1}
          min={1}
        />
      )}
    </div>
  );
}
