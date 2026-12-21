/**
 * The Simulate panel's Predicted rows (desktop app, ADR 0014): calib-light's prediction of the
 * share of markers found for the open cell, overall and by capture, beside the rendered figures.
 * It says plainly what the cell lacks before it can be scored (the server, a scenario, a
 * photometric document at a fixed exposure, a target on a robot, cameras with optics), scores on
 * demand, and marks a prediction of an earlier edit as stale.
 */

import { Button, Callout, Disclosure, InfoHint } from "@vitavision/ui";
import { useEffect } from "react";

import type { Baked } from "../kernel/etendue";
import { Figure } from "../panels/DetectionPanel";
import { blurKey, blurRequest } from "../simulate/blur/store";
import { type DocPlace, resolveDocument, useCellDocs } from "../simulate/rendered/documents";
import { percent } from "../units";
import { PREDICTED_ABOUT, type Predicted as Prediction, weakest } from "./calibLight";
import { type ScoreInputs, sameInputs, scoreCell, useScore } from "./score";
import { refreshServer, serverUrl, startServer, useLight } from "./store";

/** What keeps the cell from being scored, in a sentence; null when nothing does. */
export function blocker(current: Baked, docName: string | null, fixedExposure: boolean): string | null {
  const { scene, scenario } = current.loaded;
  if (!scenario) return "The cell has no scenario: calib-light predicts at its captures.";
  const parent = scene.targets?.[0]?.parent;
  if (!parent || !parent.includes("/")) {
    return "calib-light predicts for a target carried by a robot; this cell's target does not move.";
  }
  if ((scene.cameras ?? []).some((c) => !c.optics)) {
    return "calib-light needs every camera's physical optics (lens and sensor); a camera here has only a pinhole.";
  }
  if (docName === null) {
    return "The cell has no photometric document (photometric.json, or the project's photometric*.json; etendue station import writes one).";
  }
  if (!fixedExposure) return `${docName} meters its exposure automatically; calib-light predicts at a fixed exposure.`;
  return null;
}

/** The captures' shares as thin bars, each named on hover. */
function CaptureBars({ p }: { p: Prediction }) {
  return (
    <div
      className="flex h-6 min-w-0 items-end gap-px"
      data-testid="predicted-captures"
      aria-label="Predicted by capture"
    >
      {p.captures.map((c) => (
        <div
          key={c.capture}
          className="min-w-0.5 flex-1 rounded-sm bg-signal"
          style={{ height: `${Math.max(4, (c.share ?? 0) * 100)}%`, opacity: c.share === null ? 0.25 : 1 }}
          title={`Capture ${c.capture + 1}: ${c.share === null ? "no marker wholly in view" : percent(c.share, 1)} (${c.found.toFixed(1)} of ${c.whole} whole markers)`}
        />
      ))}
    </div>
  );
}

function Result({ p, stale }: { p: Prediction; stale: boolean }) {
  const low = weakest(p);
  const outside = p.outsideValidated.length;
  return (
    <div className={stale ? "flex min-w-0 flex-col gap-1.5 opacity-60" : "flex min-w-0 flex-col gap-1.5"}>
      <div className="grid grid-cols-3 gap-1.5">
        <Figure
          testId="predicted-found"
          label="Predicted found"
          title={`${PREDICTED_ABOUT} Over every view of every capture: ${p.overall.found.toFixed(1)} of the ${p.overall.whole} markers wholly in view.`}
          value={p.overall.share === null ? "—" : percent(p.overall.share, 1)}
          note={`${p.overall.found.toFixed(0)}/${p.overall.whole} whole`}
        />
        <Figure
          testId="predicted-weakest"
          label="Weakest capture"
          title="The capture whose views calib-light expects to find the smallest share of markers in, all cameras together."
          value={low?.share == null ? "—" : percent(low.share, 1)}
          note={low ? `capture ${low.capture + 1} of ${p.captures.length}` : "none"}
        />
        <Figure
          testId="predicted-validated"
          label="Validated"
          title={
            outside === 0
              ? "The cell is inside the region the yield model was validated in."
              : `Outside the validated region, the model extrapolates: ${p.outsideValidated.join("; ")}.`
          }
          value={outside === 0 ? "inside" : "outside"}
          note={outside === 0 ? "the model's region" : `${outside} departure${outside === 1 ? "" : "s"}`}
        />
      </div>
      <CaptureBars p={p} />
      {(p.outsideValidated.length > 0 || p.notes.length > 0) && (
        <Disclosure
          summary="calib-light's notes"
          count={p.outsideValidated.length + p.notes.length}
          defaultOpen={false}
        >
          <ul className="list-disc pl-4 text-[11px] text-fg-muted" data-testid="predicted-notes">
            {p.outsideValidated.map((n) => (
              <li key={`v${n}`}>outside validation: {n}</li>
            ))}
            {p.notes.map((n) => (
              <li key={`n${n}`}>{n}</li>
            ))}
          </ul>
        </Disclosure>
      )}
    </div>
  );
}

export function Predicted({ current, documents }: { current: Baked; documents: DocPlace | null }) {
  const light = useLight();
  const unknown = light.status === null;
  // Ask once whether the server runs; the Light workspace may not have been opened.
  useEffect(() => {
    if (unknown) void refreshServer();
  }, [unknown]);
  const score = useScore();
  const { scene, scenario, origin, label } = current.loaded;
  const cell = origin ?? `label:${label}`;
  const found = useCellDocs(documents);
  const cameras = (scene.cameras ?? []).map((c) => c.id);
  const doc = found ? (resolveDocument(found, cameras, null)?.doc ?? null) : null;
  const url = serverUrl(light);
  // Without a project there is no document to find; with one, wait until its documents are read.
  const why = documents !== null && found === null ? null : blocker(current, doc?.name ?? null, doc?.exposureS != null);
  const inputs: ScoreInputs | null =
    doc && scenario && why === null
      ? {
          scene,
          origin: origin ?? null,
          scenario,
          photometric: { document: doc.path, ...blurRequest(blurKey(cell, doc.name)) },
        }
      : null;
  const mine = score.cell === cell;
  const stale = mine && !sameInputs(score.inputs, inputs);
  return (
    <div className="flex min-w-0 flex-col gap-1.5 border-t border-line pt-2 text-xs" data-testid="predicted">
      <div className="flex min-w-0 items-center gap-1.5 text-[11px] text-fg-muted">
        <span className="shrink-0 font-medium text-fg">Predicted</span>
        <span className="min-w-0 truncate">calib-light's yield model{doc ? ` · ${doc.name}` : ""}</span>
        <InfoHint label="About the prediction">{PREDICTED_ABOUT}</InfoHint>
        <span className="ml-auto shrink-0">
          {url !== null && (
            <Button
              size="sm"
              variant={mine && !stale && score.result ? "ghost" : "secondary"}
              loading={score.running}
              disabled={inputs === null}
              onClick={() => inputs && void scoreCell(cell, inputs)}
              data-testid="predicted-score"
            >
              {mine && score.result ? "Score again" : "Score with calib-light"}
            </Button>
          )}
        </span>
      </div>
      {url === null && (
        <p className="text-[11px] text-fg-muted" data-testid="predicted-offline">
          calib-light is not running.{" "}
          <Button size="sm" variant="ghost" loading={light.busy === "starting"} onClick={() => void startServer()}>
            Start it
          </Button>{" "}
          (the Light workspace shows why it cannot start).
        </p>
      )}
      {why !== null && (
        <p className="text-[11px] text-fg-muted" data-testid="predicted-blocked">
          {why}
        </p>
      )}
      {mine && score.error && (
        <Callout tone="error" title="calib-light could not score the cell">
          <span data-testid="predicted-error">{score.error}</span>
        </Callout>
      )}
      {mine && score.result && <Result p={score.result} stale={stale} />}
      {stale && score.result && (
        <p className="text-[11px] text-fg-muted" data-testid="predicted-stale">
          The cell or its document changed since: score again to update.
        </p>
      )}
    </div>
  );
}
