/**
 * A replay's report (`replay_report.json`, P24e) beside the real run: what each camera's images
 * show (exposure, paper and ink, contrast, detections), and the replay's calibration against its
 * truth (the real calibration) with the real run's own residuals and, when the dataset was
 * twinned, calibration-rs's σ of each real parameter. A calibration that failed is a result: its
 * error is shown, and the images stay browsable.
 */

import { Badge, Button, Callout } from "@vitavision/ui";

import { WORKFLOW } from "../../calibrate/SolverView";
import type { ReplayReport } from "../../kernel/replay";
import type { TwinReport } from "../../kernel/real";
import { metres, mm, ms, percent, residual, residualPx, withUnit } from "../../units";
import { Num } from "../Figures";

const TH = "px-1.5 py-1 text-right font-medium whitespace-nowrap";
const TD = "px-1.5 py-1 text-right font-mono tabular-nums whitespace-nowrap";

/** A signed difference to `digits` decimals, with its unit's text after (no unit: a bare number). */
const signed = (v: number, digits: number) => (Number.isFinite(v) ? (v >= 0 ? "+" : "") + v.toFixed(digits) : "—");

function Levels({ report }: { report: ReplayReport }) {
  return (
    <section aria-label="Image levels" className="flex flex-col gap-1">
      <h3 className="text-xs font-medium">What the images show</h3>
      <div className="overflow-auto">
        <table className="w-full text-[11px]" data-testid="replay-levels">
          <caption className="sr-only">Exposure, levels and detections per camera</caption>
          <thead className="text-fg-muted">
            <tr>
              <th className="px-1.5 py-1 text-left font-medium">Camera</th>
              <th className={TH} title="Exposure (clamped to its range when marked)">
                Exposure
              </th>
              <th className={TH} title="Mean paper / ink level about the features, DN">
                Paper / ink
              </th>
              <th className={TH} title="Michelson contrast (W − B) / (W + B)">
                Contrast
              </th>
              <th className={TH} title="Share of saturated pixels">
                Sat.
              </th>
              <th className={TH} title="Features detected of those the camera sees, and their RMS against the truth">
                Detected
              </th>
            </tr>
          </thead>
          <tbody>
            {report.cameras.map((c) => (
              <tr key={c.camera} className="border-t border-line" data-camera={c.camera}>
                <td className="px-1.5 py-1">{c.camera}</td>
                <td className={TD}>
                  <Num value={c.exposure.exposure_s}>{ms(c.exposure.exposure_s, 2)}</Num>
                  {c.exposure.clamped ? ` (${c.exposure.clamped})` : ""}
                </td>
                <td className={TD}>
                  <Num value={c.white_dn}>{c.white_dn.toFixed(0)}</Num> /{" "}
                  <Num value={c.black_dn}>{c.black_dn.toFixed(0)}</Num>
                </td>
                <td className={TD}>
                  <Num value={c.michelson}>{c.michelson.toFixed(2)}</Num>
                </td>
                <td className={TD}>
                  <Num value={c.saturated_fraction}>
                    {c.saturated_fraction == null ? "—" : percent(c.saturated_fraction, 1)}
                  </Num>
                </td>
                <td className={TD}>
                  <Num value={c.features_detected}>{c.features_detected}</Num> /{" "}
                  <Num value={c.features_expected}>{c.features_expected}</Num>
                  {c.detection_rms_px != null && (
                    <span className="block text-fg-muted">
                      <Num value={c.detection_rms_px}>{residualPx(c.detection_rms_px, 3)}</Num>
                    </span>
                  )}
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  );
}

/** One row of label, replay figure and the real run's beside it. */
function Pair({
  label,
  replay,
  real,
  title,
}: {
  label: string;
  replay: React.ReactNode;
  real?: React.ReactNode;
  title?: string;
}) {
  return (
    <tr className="border-t border-line">
      <td className="px-1.5 py-1" title={title}>
        {label}
      </td>
      <td className={TD}>{replay}</td>
      <td className={`${TD} text-fg-muted`}>{real ?? ""}</td>
    </tr>
  );
}

function Calibration({ report, twin }: { report: ReplayReport; twin: TwinReport | null }) {
  const c = report.calibration;
  if (!c) return null;
  const [heDeg, heMm] = c.handeye;
  const eyeToHand = c.handeye_lever_m != null;
  const sigma = (camera: string, name: string) => twin?.estimate.find((e) => e.label === `${camera} ${name}`)?.sigma;
  return (
    <>
      <section aria-label="Against the real run" className="flex flex-col gap-1">
        <h3 className="text-xs font-medium">The replay's calibration against its truth</h3>
        <div className="overflow-auto">
          <table className="w-full text-[11px]" data-testid="replay-versus">
            <caption className="sr-only">The replay's figures beside the real run's</caption>
            <thead className="text-fg-muted">
              <tr>
                <th className="px-1.5 py-1 text-left font-medium" />
                <th className={TH}>Replay</th>
                <th className={TH}>Real run</th>
              </tr>
            </thead>
            <tbody>
              <Pair
                label="reprojection RMS"
                title="Euclidean RMS of the residuals"
                replay={<Num value={c.residuals.rms_px}>{residualPx(c.residuals.rms_px)}</Num>}
                real={<Num value={report.real.rms_px}>{residualPx(report.real.rms_px)}</Num>}
              />
              <Pair
                label="mean error"
                replay={<Num value={c.residuals.mean_px}>{residualPx(c.residuals.mean_px)}</Num>}
                real={<Num value={report.real.mean_px}>{residualPx(report.real.mean_px)}</Num>}
              />
              <Pair
                label="points"
                replay={<Num value={c.residuals.count}>{c.residuals.count}</Num>}
                real={<Num value={report.real.count}>{report.real.count}</Num>}
              />
              <Pair
                label={eyeToHand ? "hand-eye rig_se3_base" : "hand-eye gripper_se3_rig"}
                title="The hand-eye's error: rotation, translation (the number the check judges)"
                replay={
                  <>
                    <Num value={heDeg}>{withUnit(heDeg, 4, "°")}</Num> · <Num value={heMm}>{mm(heMm / 1000, 3)}</Num>
                  </>
                }
              />
              {eyeToHand && (
                <Pair
                  label="rig position in the base"
                  title="base_se3_rig's translation error: free of the hand-eye rotation's lever arm"
                  replay={<Num value={c.handeye_position_mm}>{mm(c.handeye_position_mm / 1000, 3)}</Num>}
                  real={
                    <span title="The truth's base-to-rig distance, the lever arm of rig_se3_base's translation">
                      lever <Num value={c.handeye_lever_m}>{metres(c.handeye_lever_m ?? Number.NaN, 3)}</Num>
                    </span>
                  }
                />
              )}
              {c.target && (
                <Pair
                  label="target pose"
                  replay={
                    <>
                      <Num value={c.target[0]}>{withUnit(c.target[0], 4, "°")}</Num> ·{" "}
                      <Num value={c.target[1]}>{mm(c.target[1] / 1000, 3)}</Num>
                    </>
                  }
                />
              )}
              {c.cover_thickness_m && (
                <Pair
                  label="cover thickness"
                  title="Estimated, against the cell's"
                  replay={<Num value={c.cover_thickness_m[0]}>{mm(c.cover_thickness_m[0], 3)}</Num>}
                  real={
                    <>
                      cell <Num value={c.cover_thickness_m[1]}>{mm(c.cover_thickness_m[1], 3)}</Num>
                    </>
                  }
                />
              )}
            </tbody>
          </table>
        </div>
      </section>
      <section aria-label="Cameras against the truth" className="flex flex-col gap-1">
        <h3 className="text-xs font-medium">Each camera, estimate − truth</h3>
        <div className="overflow-auto">
          <table className="w-full text-[11px]" data-testid="replay-cameras">
            <caption className="sr-only">Intrinsics and rig errors per camera</caption>
            <thead className="text-fg-muted">
              <tr>
                <th className="px-1.5 py-1 text-left font-medium">Camera</th>
                {["fx", "fy", "cx", "cy"].map((n) => (
                  <th key={n} className={TH} title={`${n} − truth, px${twin ? "; under it the real run's σ" : ""}`}>
                    {n}
                  </th>
                ))}
                <th className={TH} title="cam_se3_rig: rotation, translation">
                  In the rig
                </th>
              </tr>
            </thead>
            <tbody>
              {c.cameras.map((e) => (
                <tr key={e.camera} className="border-t border-line align-top" data-camera={e.camera}>
                  <td className="px-1.5 py-1">{e.camera}</td>
                  {(["fx", "fy", "cx", "cy"] as const).map((n, j) => {
                    const s = sigma(e.camera, n);
                    return (
                      <td key={n} className={TD}>
                        <Num value={e.intrinsics_px[j]}>{signed(e.intrinsics_px[j]!, 3)}</Num>
                        {s != null && (
                          <span className="block text-fg-muted" title="The real run's σ (calibration-rs)">
                            σ <Num value={s}>{residual(s, 2)}</Num>
                          </span>
                        )}
                      </td>
                    );
                  })}
                  <td className={TD}>
                    <Num value={e.extrinsics[0]}>{withUnit(e.extrinsics[0], 3, "°")}</Num>
                    <span className="block">
                      <Num value={e.extrinsics[1]}>{mm(e.extrinsics[1] / 1000, 3)}</Num>
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <div className="flex flex-col gap-0.5 text-[11px] text-fg-muted" data-testid="replay-distortion">
          <span>Distortion k1 k2 k3 p1 p2 and Scheimpflug tilt x y − truth</span>
          {c.cameras.map((e) => (
            <span key={e.camera} className="font-mono break-all">
              {e.camera} {e.distortion.map((d) => signed(d, 6)).join(" ")} · tilt{" "}
              <Num value={e.tilt_deg[0]}>{signed(e.tilt_deg[0], 4)}</Num>{" "}
              <Num value={e.tilt_deg[1]}>{signed(e.tilt_deg[1], 4)}</Num>°
            </span>
          ))}
        </div>
        {!twin && (
          <p className="text-[11px] text-fg-muted">Twin the dataset to see the real run's σ beside each error.</p>
        )}
      </section>
    </>
  );
}

function ClosureView({ report }: { report: ReplayReport }) {
  const c = report.closure;
  if (!c) return null;
  // The hand-eye judged: without the turn the reference camera's principal-point error implies.
  const deg = c.handeye_invariant_deg;
  const dist = c.handeye_invariant_mm;
  return (
    <section aria-label="Closure" className="flex flex-col gap-1 text-xs" data-testid="replay-closure">
      <div className="flex items-center gap-2">
        <h3 className="font-medium">Closure check</h3>
        <Badge tone={c.pass ? "normal" : "defect"}>{c.pass ? "pass" : "fail"}</Badge>
      </div>
      <p className="font-mono text-[11px] text-fg-muted">
        RMS <Num value={c.reprojection_rms_px}>{residualPx(c.reprojection_rms_px)}</Num> ≤ 0.1 px · hand-eye{" "}
        {deg == null || dist == null ? (
          <>
            <Num value={c.handeye_mm}>{mm(c.handeye_mm / 1000, 3)}</Num> ≤ 0.1 mm,{" "}
            <Num value={c.handeye_deg}>{withUnit(c.handeye_deg, 4, "°")}</Num> ≤ 0.01°
          </>
        ) : (
          <>
            <span
              title={`Hand-eye error without ${c.reference_camera ?? "the reference camera"}'s principal-point turn`}
            >
              <Num value={dist}>{mm(dist / 1000, 3)}</Num> ≤ 0.1 mm, <Num value={deg}>{withUnit(deg, 4, "°")}</Num> ≤
              0.01°
            </span>{" "}
            (as calibrated <Num value={c.handeye_mm}>{mm(c.handeye_mm / 1000, 3)}</Num>,{" "}
            <Num value={c.handeye_deg}>{withUnit(c.handeye_deg, 4, "°")}</Num>)
          </>
        )}
      </p>
    </section>
  );
}

export function ReplayReportView({
  name,
  report,
  twin,
  onUseCell,
}: {
  name: string;
  report: ReplayReport;
  /** The twin report of the real run replayed, if it was twinned (its σ). */
  twin: TwinReport | null;
  /** Edit the cell this replay ran; `null` while a replay is in flight. */
  onUseCell: (() => void) | null;
}) {
  return (
    <div className="flex min-h-0 flex-col gap-4 overflow-auto p-3" data-testid="replay-report">
      <div className="flex flex-col gap-1 text-xs">
        <div className="flex items-center gap-2">
          <span className="font-mono text-sm">{name}</span>
          <span className="text-fg-muted">{report.dataset}</span>
          {report.calibration ? (
            <Badge tone="normal">calibrated</Badge>
          ) : (
            <Badge tone="defect">calibration failed</Badge>
          )}
          {onUseCell && (
            <Button size="sm" variant="ghost" className="ml-auto" onClick={onUseCell}>
              Edit its cell
            </Button>
          )}
        </div>
        <p className="text-fg-muted">
          {report.views} views as {WORKFLOW[report.workflow]}
          {report.real_workflow !== report.workflow ? ` (real: ${WORKFLOW[report.real_workflow]})` : ""} · cover model{" "}
          {report.cover.model}
          {report.cover.cell_thickness_m != null ? ` (cell's cover ${mm(report.cover.cell_thickness_m, 2)})` : ""} ·
          focus {metres(report.focus_distance_m, 3)} {report.focus_from_cell ? "(the cell's)" : "(from the views)"}
        </p>
        {report.station && (
          <p className="text-fg-muted" data-testid="replay-station">
            Station: target {mm(report.station.target_height_m[1], 0)} above the table (median), lowest{" "}
            {mm(report.station.target_lowest_m, 0)}, tilted up to {withUnit(report.station.target_max_tilt_deg, 1, "°")}
            {report.station.views_through_table > 0
              ? `; ${report.station.views_through_table} views reach the table's plane`
              : ""}
          </p>
        )}
        {(report.notes ?? []).map((n) => (
          <p key={n} className="text-fg-muted">
            {n}
          </p>
        ))}
      </div>
      {!report.calibration && (
        <Callout tone="error" title="The replay's calibration failed">
          <p className="font-mono text-xs whitespace-pre-wrap" data-testid="replay-calibration-error">
            {report.calibration_error ?? "no reason given"}
          </p>
          <p className="mt-1 text-xs">The images and their detections are still shown: they may say why.</p>
        </Callout>
      )}
      <ClosureView report={report} />
      <Levels report={report} />
      <Calibration report={report} twin={twin} />
      {!report.calibration && (
        <p className="text-xs text-fg-muted">
          The real run: reprojection RMS <Num value={report.real.rms_px}>{residualPx(report.real.rms_px)}</Num> over{" "}
          {report.real.count} points.
        </p>
      )}
    </div>
  );
}
