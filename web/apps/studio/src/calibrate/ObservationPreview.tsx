/**
 * The controls panel's Dataset fold in a browser: live analytical observations of the open cell
 * (exact, or with sensor noise, outliers and dropouts) and their totals; rendering and the
 * calibration are the desktop app's.
 */

import type { Observations } from "@etendue/wasm";
import { InfoHint } from "@vitavision/ui";

import { Rows } from "../panels/controls/Fold";
import { type CalibrateForm, NoiseFields, SourceControl } from "./observationForm";

/** Totals over every capture and camera. */
function totals(o: Observations) {
  let views = 0;
  let points = 0;
  let outliers = 0;
  let stripe = 0;
  for (const c of o.captures) {
    for (const v of c.views) {
      if (v.points.length > 0) views++;
      points += v.points.length;
      outliers += v.points.filter((p) => p.outlier).length;
      stripe += v.laser.length;
    }
  }
  return { captures: o.captures.length, views, points, outliers, stripe };
}

export function ObservationPreview({
  form,
  onForm,
  lasers,
  observations,
}: {
  form: CalibrateForm;
  onForm: (form: CalibrateForm) => void;
  lasers: boolean;
  observations: Observations | null;
}) {
  const t = observations ? totals(observations) : null;
  return (
    <div className="flex min-w-0 flex-col gap-2" data-testid="observation-preview">
      <Rows>
        <SourceControl
          value={form.source === "detected" ? "exact" : form.source}
          onChange={(source) => onForm({ ...form, source })}
          detected={false}
        />
      </Rows>
      {form.source === "noisy" && (
        <NoiseFields
          noise={form.noise}
          onChange={(noise) => onForm({ ...form, noise })}
          lasers={lasers}
          trials={false}
        />
      )}
      {t && (
        <p className="font-mono text-[11px] text-fg-muted tabular-nums" data-testid="observation-totals">
          {t.captures} captures · {t.views} views · {t.points} points
          {t.outliers > 0 ? ` (${t.outliers} outliers)` : ""}
          {t.stripe > 0 ? ` · ${t.stripe} stripe pixels` : ""}
        </p>
      )}
      <p className="flex items-center gap-1.5 text-[11px] text-fg-muted">
        Rendering and calibration run in the desktop app.
        <InfoHint label="About the desktop app">
          The wall shows what each camera observes across the trajectory, exact or with sensor noise and outliers.
          Blender Cycles photometric rendering, target detection and calibration-rs's solver run natively in the desktop
          app.
        </InfoHint>
      </p>
    </div>
  );
}
