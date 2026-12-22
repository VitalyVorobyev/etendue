/**
 * How a target's surface reflects: its settings, the light, the camera and polarising films on
 * the left, the surface in 3-D in the middle, and the figures against the camera's angle on the
 * right. The surface's settings are the target's own: a change here is a change of the target.
 */

import { type SeenSurface, type SurfaceReflection, type SurfaceSpec, surfaceReflection } from "@etendue/wasm";
import { LineChart } from "@vitavision/charts";
import { Dialog, Section } from "@vitavision/ui";
import { useMemo, useState } from "react";

import { Goniometer } from "./Goniometer";
import { MaterialControls } from "./MaterialControls";
import { INITIAL, MAX_ANGLE, type MaterialSetting, against, geometryOf } from "./geometry";
import { SurfaceFields } from "../panels/SurfaceEditor";
import { percent, um } from "../units";

/** As the 3-D view colours them, from the same tokens. */
const COLOURS = {
  white: "var(--color-signal)",
  black: "var(--color-fg-muted)",
  mirrored: "var(--color-defect)",
  contrast: "var(--color-normal)",
  polarised: "var(--color-warn)",
} as const;

/** To three figures. */
const brdf = (v: number): string => (v >= 100 ? v.toFixed(0) : v === 0 ? "0" : v < 1e-4 ? "<0.0001" : v.toPrecision(3));

function Figure({ label, value, title }: { label: string; value: string; title: string }) {
  return (
    <div title={title}>
      <dt className="text-[11px] text-fg-muted">{label}</dt>
      <dd className="font-mono text-sm">{value}</dd>
    </div>
  );
}

/** What the 3-D view's colours stand for. */
function Key() {
  const entries: [string, string][] = [
    ["Light", "bg-warn"],
    ["Camera", "bg-normal"],
    ["White print's light", "bg-signal"],
    ["Mirrored light, its direction dashed", "bg-defect"],
  ];
  return (
    <div className="flex flex-wrap items-center gap-x-4 text-[11px] text-fg-muted">
      {entries.map(([name, colour]) => (
        <span key={name} className="flex items-center gap-1.5">
          <span className={`size-2 rounded-full ${colour}`} />
          {name}
        </span>
      ))}
      <span>Lengths are logarithmic.</span>
    </div>
  );
}

function FilmTable({ films }: { films: SurfaceReflection["films"] }) {
  const rows: [string, SeenSurface][] = [
    ["No films", films.none],
    ["Parallel", films.parallel],
    ["Crossed", films.crossed],
  ];
  return (
    <table className="w-full text-xs" data-testid="film-table">
      <thead className="text-fg-muted">
        <tr>
          {["Films", "White", "Black", "Mirrored", "Contrast"].map((h, i) => (
            <th key={h} className={`py-1 font-normal ${i === 0 ? "text-left" : "text-right"}`}>
              {h}
            </th>
          ))}
        </tr>
      </thead>
      <tbody className="font-mono">
        {rows.map(([name, s]) => (
          <tr key={name} className="border-t border-line">
            <td className="py-1 font-sans">{name}</td>
            <td className="text-right">{brdf(s.white)}</td>
            <td className="text-right">{brdf(s.black)}</td>
            <td className="text-right">{brdf(s.mirrored)}</td>
            <td className="text-right">{percent(s.contrast)}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Charts({
  report,
  setting,
  onView,
}: {
  report: SurfaceReflection;
  setting: MaterialSetting;
  onView: (deg: number) => void;
}) {
  const common = {
    xLabel: "Camera angle (°); click to move the camera",
    xDomain: [-MAX_ANGLE, MAX_ANGLE] as [number, number],
    variant: "fluid" as const,
    height: 190,
    markers: [
      { position: setting.view, tone: "signal" as const, label: "camera" },
      { position: -setting.light, tone: "muted" as const, label: "mirror direction" },
    ],
    onPick: (x: number) => onView(Math.max(-MAX_ANGLE, Math.min(MAX_ANGLE, Math.round(x)))),
  };
  const share = (f: (s: SeenSurface) => number) => against(report.curve, (s) => 100 * f(s));
  // A logarithmic axis has no zero: what is not there is left out.
  const seen = (f: (s: SeenSurface) => number) => against(report.curve, f).filter((p) => p.y > 1e-6);
  return (
    <>
      <LineChart
        {...common}
        label="Light sent to the camera against its angle"
        yLabel="BRDF (1/sr)"
        logY
        series={[
          { name: "White print", points: seen((s) => s.white), colour: COLOURS.white },
          { name: "Black print", points: seen((s) => s.black), colour: COLOURS.black },
          { name: "Mirrored light", points: seen((s) => s.mirrored), colour: COLOURS.mirrored },
        ]}
      />
      <LineChart
        {...common}
        label="Contrast and polarisation against the camera's angle"
        yLabel="%"
        yDomain={[0, 100]}
        series={[
          { name: "Contrast", points: share((s) => s.contrast), colour: COLOURS.contrast },
          { name: "Polarised share", points: share((s) => s.polarised), colour: COLOURS.polarised },
        ]}
      />
    </>
  );
}

export function MaterialDialog({
  open,
  onOpenChange,
  surface,
  put,
  name,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  surface: SurfaceSpec;
  /** Change the surface; `null` for a read-only view. */
  put: ((next: SurfaceSpec | null, field: string) => void) | null;
  /** The target's name. */
  name: string;
}) {
  const [setting, setSetting] = useState<MaterialSetting>(INITIAL);
  const result = useMemo(() => {
    try {
      return { report: surfaceReflection(surface, geometryOf(setting)) };
    } catch (e) {
      return { problem: e instanceof Error ? e.message : String(e) };
    }
  }, [surface, setting]);
  const { report } = result;
  return (
    <Dialog
      open={open}
      onOpenChange={onOpenChange}
      title={`How ${name} reflects`}
      description="One light, one camera, and the light the surface sends in every direction."
      className="w-[min(96vw,92rem)] max-w-none"
    >
      <div className="grid h-[72vh] grid-cols-[17rem_minmax(0,1fr)_26rem] gap-4" data-testid="material-view">
        <div className="space-y-3 overflow-y-auto pr-1">
          <MaterialControls setting={setting} onChange={setSetting} />
          <Section title="Surface">
            <SurfaceFields surface={surface} put={put} />
          </Section>
        </div>
        {report ? (
          <>
            <div className="flex min-h-0 flex-col gap-1">
              <div className="min-h-0 flex-1 overflow-hidden rounded border border-line">
                <Goniometer setting={setting} report={report} />
              </div>
              <Key />
            </div>
            <div className="space-y-3 overflow-y-auto pr-1">
              <dl className="grid grid-cols-4 gap-2" data-testid="material-figures">
                <Figure
                  label="Contrast"
                  value={percent(report.seen.contrast)}
                  title="Of white against black, with the mirrored light over both"
                />
                <Figure
                  label="Mirrored"
                  value={percent(report.mirror_reflectance, 1)}
                  title="Share of the light the top face mirrors, through the films"
                />
                <Figure
                  label="Polarised"
                  value={percent(report.seen.polarised)}
                  title="Degree of linear polarisation of the white print's light, before the camera's film"
                />
                <Figure
                  label="Shift"
                  value={um(report.shift_m, 0)}
                  title="How far refraction in the cover moves the pattern at this angle"
                />
              </dl>
              <Charts report={report} setting={setting} onView={(view) => setSetting({ ...setting, view })} />
              <FilmTable films={report.films} />
              <p className="text-[11px] text-fg-muted">
                The table turns the camera&apos;s film to the light&apos;s. BRDF in 1/sr, per unit of light before its
                film.
              </p>
            </div>
          </>
        ) : (
          <p className="col-span-2 text-sm text-fg-muted">{result.problem}</p>
        )}
      </div>
    </Dialog>
  );
}
