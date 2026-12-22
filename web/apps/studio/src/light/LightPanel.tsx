/**
 * The Cell workspace's Predicted section: the share of the target's markers the detector is
 * expected to find in this light, over every camera and capture, without a render. It follows every
 * edit. Below it, a search for a better light, whose suggestions replace the cell's lights as one
 * undoable edit.
 */

import { Disclosure, InfoHint } from "@vitavision/ui";
import { useEffect, useMemo } from "react";

import { type PoseRenderProps, usePoseRender } from "../simulate/rendered/usePoseRender";
import { blurKey, blurRequest } from "../simulate/blur/store";
import { litScene, photometricOf } from "../simulate/rendered/preview";
import type { Studio } from "../state/studio";
import { Figure } from "../panels/DetectionPanel";
import { percent, withUnit } from "../units";
import { type CellRequest, type Score, limit, weakest } from "./predict";
import { askScore, usePredict } from "./predictStore";
import { Suggest } from "./Suggest";
import { LightMapView } from "./LightMapView";
import { ViewTable } from "./ViewTable";

/** An edit is settled this long after its last step (ms). */
const SETTLE_MS = 300;

const ABOUT =
  "The share of the markers wholly in view that the detector is expected to find, from the light on the target, its reflections, the lens blur, the sensor and the viewing angle. It was fitted on rendered images of coded ring grids, not on photographs.";

/** The captures' shares as thin bars, each named on hover. */
function CaptureBars({ score }: { score: Score }) {
  return (
    <div className="flex h-6 min-w-0 items-end gap-px" data-testid="predicted-captures" aria-label="By capture">
      {score.captures.map((c, k) => {
        const share = c.whole > 0 ? c.found / c.whole : null;
        const what = share === null ? "no marker wholly in view" : `${percent(share, 0)} of ${c.whole} markers`;
        return (
          <div
            key={c.id}
            className="min-w-0.5 flex-1 rounded-sm bg-signal"
            style={{ height: `${Math.max(4, (share ?? 0) * 100)}%`, opacity: share === null ? 0.25 : 1 }}
            title={`Capture ${k + 1}: ${what}`}
          />
        );
      })}
    </div>
  );
}

function Result({ score, capture }: { score: Score; capture: number }) {
  const low = weakest(score.captures);
  const why = limit(score);
  const map = score.light_maps[capture];
  const notes = [...score.outside_validated.map((n) => `Not checked against renders: ${n}.`), ...score.notes];
  return (
    <>
      <div className="grid grid-cols-3 gap-1.5">
        <Figure
          testId="predicted-found"
          label="Markers found"
          title={ABOUT}
          value={score.whole > 0 ? percent(score.share, 1) : "—"}
          note={`${score.found.toFixed(0)} of ${score.whole}`}
        />
        <Figure
          testId="predicted-weakest"
          label="Weakest capture"
          title="The capture where the smallest share is expected, all cameras together."
          value={low ? percent(low.found / low.whole, 0) : "—"}
          note={low ? `capture ${low.index + 1} of ${score.captures.length}` : "none"}
        />
        <Figure
          testId="predicted-noise"
          label="Centre noise"
          title="What the sensor's noise does to a found ring centre, per axis. Blur, distortion and calibration errors are not in it."
          value={score.whole > 0 ? withUnit(score.noise_px, 3, "px") : "—"}
          note={`contrast ${score.contrast.toFixed(2)}`}
        />
      </div>
      <CaptureBars score={score} />
      {why && (
        <p className="text-[11px] text-fg-muted" data-testid="predicted-limit">
          {why}
        </p>
      )}
      <Disclosure summary={`Each camera at capture ${capture + 1}`} defaultOpen={false}>
        <ViewTable score={score} capture={capture} />
      </Disclosure>
      {map && (
        <Disclosure summary={`Light on the target at capture ${capture + 1}`} defaultOpen={false}>
          <LightMapView map={map} />
        </Disclosure>
      )}
      {notes.length > 0 && (
        <Disclosure summary="What the prediction leaves out" count={notes.length} defaultOpen={false}>
          <ul className="list-disc pl-4 text-[11px] text-fg-muted" data-testid="predicted-notes">
            {notes.map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
        </Disclosure>
      )}
    </>
  );
}

export function LightPanel({ studio, ...props }: PoseRenderProps & { studio: Studio }) {
  const { scene, origin, scenario, label } = props.current.loaded;
  const { doc, found, settings, k } = usePoseRender(props);
  // The capture at the playhead, or the last one before it.
  const reached = props.current.baked.samples.slice(0, k + 1).filter((s) => s.capture).length;
  const capture = Math.max(0, reached - 1);
  const { overrides } = settings;
  const cell = origin ?? `label:${label}`;
  const ready = props.project === null || found !== null;
  const blur = doc ? blurRequest(blurKey(cell, doc.name)) : {};
  const text = JSON.stringify(photometricOf(doc, overrides, blur));
  const request = useMemo<CellRequest | null>(
    () =>
      ready && scenario
        ? {
            scene: litScene(scene, overrides.lights),
            origin: origin ?? null,
            scenario,
            photometric: JSON.parse(text) as CellRequest["photometric"],
          }
        : null,
    [ready, scene, overrides.lights, origin, scenario, text],
  );
  useEffect(() => {
    if (!request) return;
    const timer = setTimeout(() => void askScore(request), SETTLE_MS);
    return () => clearTimeout(timer);
  }, [request]);
  const { score, why, scoring, asked } = usePredict();
  const mine = asked !== null && request !== null && asked.origin === request.origin;
  return (
    <div className="flex min-w-0 flex-col gap-1.5 text-xs" data-testid="predicted" aria-busy={scoring}>
      <div className="flex min-w-0 items-center gap-1.5 text-[11px] text-fg-muted">
        <span className="min-w-0 truncate">Without a render{doc ? `, for ${doc.name}` : ", for a typical camera"}</span>
        <InfoHint label="About the prediction">{ABOUT}</InfoHint>
      </div>
      {!scenario && <p className="text-[11px] text-fg-muted">The cell has no captures to predict.</p>}
      {mine && why !== null && (
        <p className="text-[11px] text-fg-muted" data-testid="predicted-blocked">
          No prediction: {why}.
        </p>
      )}
      {mine && score && (
        <>
          <Result score={score} capture={capture} />
          <Suggest request={request} studio={studio} />
        </>
      )}
    </div>
  );
}
