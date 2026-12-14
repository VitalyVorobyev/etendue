/**
 * The Simulate workflow panel in browser mode: live analytical observations of the active
 * workcell (exact or with sensor noise, outliers and dropout), with per-camera coverage stats
 * and a clear note on desktop Blender Cycles rendering + solver calibration.
 */

import type { Observations } from "@etendue/wasm";
import { ReadoutStrip } from "@vitavision/ui";

import { type CalibrateForm, NoiseFields, SourceControl } from "../panels/CalibratePanel";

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
    <div className="flex min-w-0 flex-col gap-4" data-testid="observation-preview">
      <div className="space-y-1">
        <div className="text-xs font-semibold uppercase tracking-wide text-signal">1. Observations</div>
        <p className="text-xs text-fg-muted">
          Inspect what each camera observes across the trajectory (exact truth or with sensor noise &amp; outliers).
        </p>
      </div>
      <SourceControl
        value={form.source === "detected" ? "exact" : form.source}
        onChange={(source) => onForm({ ...form, source })}
        detected={false}
      />
      {form.source === "noisy" && (
        <NoiseFields
          noise={form.noise}
          onChange={(noise) => onForm({ ...form, noise })}
          lasers={lasers}
          trials={false}
        />
      )}
      {t && (
        <div className="space-y-2">
          <ReadoutStrip
            items={[
              { label: "captures", value: t.captures },
              { label: "views", value: t.views },
              { label: "points", value: t.points },
            ]}
          />
          <p className="font-mono text-xs text-fg-muted" data-testid="observation-totals">
            {t.captures} captures · {t.views} views · {t.points} points
            {t.outliers > 0 ? ` (${t.outliers} outliers)` : ""}
            {t.stripe > 0 ? ` · ${t.stripe} stripe pixels` : ""}
          </p>
        </div>
      )}
      <div className="space-y-1 border-t border-line pt-3">
        <div className="text-xs font-semibold uppercase tracking-wide text-fg-muted">
          2. Photometric Render &amp; Solve
        </div>
        <p className="text-xs text-fg-muted">
          Blender Cycles photometric rendering, optical target detection, and full calibration-rs solver runs execute
          natively in the desktop app.
        </p>
      </div>
    </div>
  );
}
