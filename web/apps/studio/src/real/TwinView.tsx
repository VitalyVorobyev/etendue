/**
 * A real calibration against its twin (`etendue real twin`'s report, P20e): what the real run
 * found and how sure calibration-rs is of it, the noise the twin was observed with, and where
 * the two differ — each camera's residual level and whiteness, each parameter's σ and scatter,
 * each view's residuals and the residual maps. A real run that matches its twin is a cell
 * etendue's simulation (and calibration-rs's models) describe.
 */

import { Badge, Disclosure, Tabs } from "@vitavision/ui";
import { useState } from "react";

import { QualityView, WORKFLOW } from "../calibrate/SolverView";
import type { CameraVersus, TwinReport } from "../kernel/real";
import { deg, mm, px, residual, residualPx, um } from "../units";
import { Num, Ratio, score } from "./Figures";
import { ParamTable } from "./ParamTable";
import { ResidualMaps } from "./ResidualMapView";
import { ViewChart } from "./ViewChart";

type Tab = "summary" | "parameters" | "views" | "maps";

function NoiseModel({ report }: { report: TwinReport }) {
  const n = report.noise;
  const laser = n.laser_sigma_px ?? 0;
  const pixel = n.pixel_sigma_px ?? 0;
  const item = (label: string, value: number, text: string) => (
    <div className="flex flex-col">
      <dt className="text-fg-muted">{label}</dt>
      <dd className="font-mono">
        <Num value={value}>{text}</Num>
      </dd>
    </div>
  );
  return (
    <dl className="grid grid-cols-[repeat(auto-fill,minmax(9rem,1fr))] gap-3 text-xs" data-testid="real-noise">
      {item("Pixel σ", pixel, px(pixel, 4))}
      {laser > 0 && item("Laser σ", laser, px(laser, 4))}
      {item("Robot rotation σ", n.robot_rot_sigma_rad ?? 0, deg(n.robot_rot_sigma_rad ?? 0, 4))}
      {item("Robot translation σ", n.robot_trans_sigma_m ?? 0, mm(n.robot_trans_sigma_m ?? 0, 3))}
      {report.view_scatter != null && item("View scatter", report.view_scatter, report.view_scatter.toFixed(2))}
    </dl>
  );
}

function CameraRows({ cameras }: { cameras: readonly CameraVersus[] }) {
  const cell = "px-2 py-1 text-right font-mono";
  return (
    <div className="overflow-auto">
      <table className="w-full text-xs" data-testid="real-cameras">
        <caption className="sr-only">Residuals per camera, real and twin</caption>
        <thead className="text-fg-muted">
          <tr>
            <th className="px-2 py-1 text-left font-medium">Camera</th>
            <th className="px-2 py-1 text-right font-medium">RMS px real / twin</th>
            <th className="px-2 py-1 text-right font-medium">Ratio</th>
            <th className="px-2 py-1 text-right font-medium">Across the image real / twin</th>
            <th className="px-2 py-1 text-right font-medium">Within views real / twin</th>
            <th className="px-2 py-1 text-right font-medium">Radial px, centre → corners (real)</th>
          </tr>
        </thead>
        <tbody>
          {cameras.map((c) => (
            <CameraRow key={c.camera} c={c} cell={cell} />
          ))}
        </tbody>
      </table>
    </div>
  );
}

function CameraRow({ c, cell }: { c: CameraVersus; cell: string }) {
  return (
    <>
      <tr className="border-t border-line" data-camera={c.camera}>
        <td className="px-2 py-1">{c.camera}</td>
        <td className={cell}>
          <Num value={c.real.rms_axis_px}>{residual(c.real.rms_axis_px)}</Num> /{" "}
          <Num value={c.twin.rms_axis_px}>{residual(c.twin.rms_axis_px)}</Num>
        </td>
        <td className={cell}>
          <Ratio value={c.rms_ratio} />
        </td>
        <td className={cell}>
          <Num value={c.real.spatial}>{score(c.real.spatial)}</Num> /{" "}
          <Num value={c.twin.spatial}>{score(c.twin.spatial)}</Num>
        </td>
        <td className={cell}>
          <Num value={c.real.view}>{score(c.real.view)}</Num> / <Num value={c.twin.view}>{score(c.twin.view)}</Num>
        </td>
        <td className={cell}>
          {(["centre", "inner", "outer", "corners"] as const).map((ring, i) => {
            const r = c.real.radial_px[i];
            return (
              <span key={ring} title={`${ring} ring`}>
                {i > 0 && " "}
                <Num value={r}>{r == null ? "—" : residual(r, 3)}</Num>
              </span>
            );
          })}
        </td>
      </tr>
      {c.laser && (
        <tr className="text-fg-muted" data-laser={c.camera}>
          <td className="px-2 py-1">laser stripe</td>
          <td className={cell}>
            <Num value={c.laser.real.rms_px}>{residual(c.laser.real.rms_px)}</Num> /{" "}
            <Num value={c.laser.twin.rms_px}>{residual(c.laser.twin.rms_px)}</Num>
          </td>
          <td className={cell}>
            <Ratio value={c.laser.rms_ratio} />
          </td>
          <td className={cell} colSpan={3}>
            from the plane <Num value={c.laser.real.rms_m}>{um(c.laser.real.rms_m)}</Num> /{" "}
            <Num value={c.laser.twin.rms_m}>{um(c.laser.twin.rms_m)}</Num> · {c.laser.real.pixels} /{" "}
            {c.laser.twin.pixels} pixels
          </td>
        </tr>
      )}
    </>
  );
}

function Summary({ report }: { report: TwinReport }) {
  return (
    <div className="flex flex-col gap-4">
      <section aria-label="Noise model" className="flex flex-col gap-2">
        <h3 className="text-xs font-medium">The noise the twin was observed with</h3>
        <p className="text-xs text-fg-muted">
          The level the real residuals imply: calibration-rs's reprojection σ, and the robot pose error it weighed the
          pose corrections with.
          {report.view_scatter != null &&
            " Its view scatter is how much more the real views vary than that noise predicts; the real σ are scaled by it."}
        </p>
        <NoiseModel report={report} />
      </section>
      <section aria-label="Residuals per camera" className="flex flex-col gap-2">
        <h3 className="text-xs font-medium">Residuals per camera</h3>
        <p className="text-xs text-fg-muted">
          The twin's residuals are white by construction, so its whiteness scores are the reference (about 1, a little
          less after the fit). A real score well above the twin's is structure the models do not explain; the radial
          column is its mean outward residual in four rings.
        </p>
        <CameraRows cameras={report.versus.cameras} />
      </section>
      <section aria-label="Verdicts" className="grid gap-4 @3xl:grid-cols-2">
        {(["real", "twin"] as const).map((side) => {
          const q = report[side].quality;
          return (
            <div key={side} className="flex flex-col gap-1 text-xs" data-testid={`verdict-${side}`}>
              <h3 className="font-medium">{side === "real" ? "The real run" : "The twin (first trial)"}</h3>
              <p className="font-mono text-fg-muted">
                mean <Num value={report[side].mean_px}>{residualPx(report[side].mean_px)}</Num> · rms per axis{" "}
                <Num value={report[side].rms_axis_px}>{residualPx(report[side].rms_axis_px)}</Num> · max{" "}
                <Num value={report[side].max_px}>{residualPx(report[side].max_px)}</Num> over {report[side].points}{" "}
                points
              </p>
              {q ? <QualityView quality={q} cameras={report.cameras} /> : <p className="text-fg-muted">no verdict</p>}
            </div>
          );
        })}
      </section>
    </div>
  );
}

export function TwinView({ report }: { report: TwinReport }) {
  const [tab, setTab] = useState<Tab>("summary");
  const tabs: { id: Tab; label: string }[] = [
    { id: "summary", label: "Summary" },
    { id: "parameters", label: "Parameters" },
    { id: "views", label: "Per view" },
    { id: "maps", label: "Residual maps" },
  ];
  return (
    <div className="@container flex min-w-0 flex-col gap-3" data-testid="twin-report">
      <div className="flex flex-wrap items-center gap-2 text-sm">
        <span className="font-medium">{report.dataset}</span>
        <span className="text-fg-muted">
          {WORKFLOW[report.workflow]} · {report.cameras.join(", ")} · {report.usable_views} of {report.total_views}{" "}
          views · twin over {report.trials} trial{report.trials === 1 ? "" : "s"}, seed {report.noise.seed ?? 0}
        </span>
        {report.real.quality && <Badge tone="neutral">real: {report.real.quality.verdict}</Badge>}
      </div>
      {report.rejected.length > 0 && (
        <Disclosure summary="Detections the dataset runner left out" count={report.rejected.length}>
          <ul className="font-mono text-xs text-fg-muted" data-testid="real-rejected">
            {report.rejected.map((r) => (
              <li key={`${r.camera}/${r.image}`}>
                {r.camera} {r.image}: {r.reason}
              </li>
            ))}
          </ul>
        </Disclosure>
      )}
      <Tabs items={tabs} active={tab} onSelect={setTab} label="Twin report" idPrefix="twin" />
      <div role="tabpanel" id={`twin-panel-${tab}`} aria-labelledby={`twin-tab-${tab}`} className="min-w-0">
        {tab === "summary" && <Summary report={report} />}
        {tab === "parameters" && <ParamTable report={report} />}
        {tab === "views" && <ViewChart report={report} />}
        {tab === "maps" && <ResidualMaps maps={report.maps} />}
      </div>
    </div>
  );
}
