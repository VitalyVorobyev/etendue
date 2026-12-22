/**
 * Structured visual editors and interactive previews for library components (`camera`, `target`,
 * `head`, `rig`) and workcell illumination stations, replacing raw JSON editing by default.
 */

import type { CameraTemplate, LibraryItem, TargetPart, TargetSpec } from "@etendue/wasm";
import { Button, Field, NumberInput, ReadoutStrip, Select, VectorInput } from "@vitavision/ui";
import { CircleDot, ExternalLink, PackagePlus } from "lucide-react";
import { useMemo } from "react";

import type { Project } from "../io/project";
import { analyse as analyseHead } from "../optics/analysis";
import { fromItem as headFromItem } from "../optics/design";
import { HeadView } from "../optics/HeadView";
import { RangeViews } from "../optics/RangeViews";
import { MaterialButton } from "../material/MaterialButton";
import { SurfaceEditor } from "../panels/SurfaceEditor";
import { TargetEditor } from "../panels/TargetEditor";
import { analyse as analyseRig } from "../rigs/analysis";
import { fromItem as rigFromItem } from "../rigs/design";
import { RigView } from "../rigs/RigView";
import { IDENTITY } from "../scene/edit";
import { DEG, mm, percent, px } from "../units";

const GRID = "grid grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-3";

/** Structured form for a `CameraTemplate`: resolution, projection, intrinsics, distortion. */
export function CameraTemplateForm({
  part,
  onChange,
  disabled,
}: {
  part: CameraTemplate;
  onChange: (c: CameraTemplate) => void;
  disabled: boolean;
}) {
  const { intrinsics, projection, distortion, sensor } = part.params;
  const projType = projection.type;
  const sensorType = sensor.type;
  const distType = distortion.type;

  const setIntrinsics = (patch: Partial<typeof intrinsics>) =>
    onChange({
      ...part,
      params: { ...part.params, intrinsics: { ...intrinsics, ...patch } },
    });

  const setProjType = (type: "pinhole" | "equidistant") => {
    const nextProj = type === "pinhole" ? ({ type: "pinhole" } as const) : ({ type: "equidistant" } as const);
    onChange({ ...part, params: { ...part.params, projection: nextProj } });
  };

  const setSensorType = (type: "identity" | "scheimpflug") => {
    const nextSensor =
      type === "identity" ? ({ type: "identity" } as const) : ({ type: "scheimpflug", tilt_x: 0, tilt_y: 0 } as const);
    onChange({ ...part, params: { ...part.params, sensor: nextSensor } });
  };

  const setDistType = (type: "none" | "brown_conrady5" | "kannala_brandt4") => {
    const nextDist =
      type === "none"
        ? ({ type: "none" } as const)
        : type === "brown_conrady5"
          ? ({ type: "brown_conrady5", k1: 0, k2: 0, k3: 0, p1: 0, p2: 0, iters: 8 } as const)
          : ({ type: "kannala_brandt4", k1: 0, k2: 0, k3: 0, k4: 0, iters: 8 } as const);
    onChange({ ...part, params: { ...part.params, distortion: nextDist } });
  };

  return (
    <div className="space-y-4">
      <ReadoutStrip
        items={[
          { label: "resolution", value: `${part.resolution[0]}×${part.resolution[1]} px` },
          { label: "fx / fy", value: `${px(intrinsics.fx, 1)} / ${px(intrinsics.fy, 1)}` },
          { label: "projection", value: projType },
          { label: "sensor", value: sensorType },
        ]}
      />
      <div className={GRID}>
        <Field label="Resolution" as="group">
          <VectorInput
            aria-label="Camera resolution"
            labels={["w", "h"]}
            unit="px"
            precision={0}
            min={1}
            step={1}
            value={part.resolution}
            disabled={disabled}
            onValueChange={(v) =>
              onChange({ ...part, resolution: [Math.max(1, Math.round(v[0]!)), Math.max(1, Math.round(v[1]!))] })
            }
          />
        </Field>
        <Field label="Projection model">
          <Select
            aria-label="Projection model"
            value={projType}
            disabled={disabled}
            options={[
              { value: "pinhole", label: "Pinhole" },
              { value: "equidistant", label: "Equidistant (fisheye)" },
            ]}
            onValueChange={(v) => (v === "pinhole" || v === "equidistant") && setProjType(v)}
          />
        </Field>
        <Field label="Sensor mount">
          <Select
            aria-label="Sensor mount"
            value={sensorType}
            disabled={disabled}
            options={[
              { value: "identity", label: "Untilted (standard)" },
              { value: "scheimpflug", label: "Scheimpflug (tilted)" },
            ]}
            onValueChange={(v) => (v === "identity" || v === "scheimpflug") && setSensorType(v)}
          />
        </Field>
        <Field label="Distortion model">
          <Select
            aria-label="Distortion model"
            value={distType}
            disabled={disabled}
            options={[
              { value: "none", label: "None" },
              { value: "brown_conrady5", label: "Brown-Conrady (5-param)" },
              { value: "kannala_brandt4", label: "Kannala-Brandt (k1-k4)" },
            ]}
            onValueChange={(v) => (v === "none" || v === "brown_conrady5" || v === "kannala_brandt4") && setDistType(v)}
          />
        </Field>
      </div>
      <div className={GRID}>
        <Field label="fx (px)">
          <NumberInput
            aria-label="fx"
            value={intrinsics.fx}
            precision={2}
            min={1}
            disabled={disabled}
            onValueChange={(fx) => setIntrinsics({ fx })}
          />
        </Field>
        <Field label="fy (px)">
          <NumberInput
            aria-label="fy"
            value={intrinsics.fy}
            precision={2}
            min={1}
            disabled={disabled}
            onValueChange={(fy) => setIntrinsics({ fy })}
          />
        </Field>
        <Field label="cx (px)">
          <NumberInput
            aria-label="cx"
            value={intrinsics.cx}
            precision={2}
            disabled={disabled}
            onValueChange={(cx) => setIntrinsics({ cx })}
          />
        </Field>
        <Field label="cy (px)">
          <NumberInput
            aria-label="cy"
            value={intrinsics.cy}
            precision={2}
            disabled={disabled}
            onValueChange={(cy) => setIntrinsics({ cy })}
          />
        </Field>
      </div>
      {sensor.type === "scheimpflug" && (
        <div className={GRID}>
          <Field label="Sensor tilt X (°)">
            <NumberInput
              aria-label="Tilt X"
              value={sensor.tilt_x * DEG}
              precision={3}
              disabled={disabled}
              onValueChange={(v) =>
                onChange({
                  ...part,
                  params: { ...part.params, sensor: { ...sensor, tilt_x: v / DEG } },
                })
              }
            />
          </Field>
          <Field label="Sensor tilt Y (°)">
            <NumberInput
              aria-label="Tilt Y"
              value={sensor.tilt_y * DEG}
              precision={3}
              disabled={disabled}
              onValueChange={(v) =>
                onChange({
                  ...part,
                  params: { ...part.params, sensor: { ...sensor, tilt_y: v / DEG } },
                })
              }
            />
          </Field>
        </div>
      )}
      {distortion.type === "brown_conrady5" && (
        <div className={GRID}>
          {(["k1", "k2", "k3", "p1", "p2"] as const).map((k) => (
            <Field key={k} label={k}>
              <NumberInput
                aria-label={k}
                value={distortion[k]}
                precision={6}
                step="any"
                disabled={disabled}
                onValueChange={(val) =>
                  onChange({ ...part, params: { ...part.params, distortion: { ...distortion, [k]: val } } })
                }
              />
            </Field>
          ))}
        </div>
      )}
      {distortion.type === "kannala_brandt4" && (
        <div className={GRID}>
          {(["k1", "k2", "k3", "k4"] as const).map((k) => (
            <Field key={k} label={k}>
              <NumberInput
                aria-label={k}
                value={distortion[k]}
                precision={6}
                step="any"
                disabled={disabled}
                onValueChange={(val) =>
                  onChange({ ...part, params: { ...part.params, distortion: { ...distortion, [k]: val } } })
                }
              />
            </Field>
          ))}
        </div>
      )}
    </div>
  );
}

/** Structured editor for a library `TargetPart`, reusing `TargetEditor` & `SurfaceEditor`. */
export function TargetLibraryForm({
  part,
  name,
  onChange,
  disabled,
}: {
  part: TargetPart;
  name: string;
  onChange: (t: TargetPart) => void;
  disabled: boolean;
}) {
  const spec: TargetSpec = useMemo(
    () => ({
      id: name || "target",
      parent: "world",
      parent_se3_self: IDENTITY,
      geometry: part.geometry,
      ...(part.surface ? { surface: part.surface } : {}),
    }),
    [name, part],
  );
  const set = disabled
    ? null
    : (next: TargetSpec) => {
        const updated: TargetPart = { geometry: next.geometry };
        if (next.surface) updated.surface = next.surface;
        onChange(updated);
      };
  return (
    <div className="space-y-3">
      <TargetEditor target={spec} extent={undefined} set={set} />
      <SurfaceEditor target={spec} set={set} />
      <MaterialButton target={spec} set={set} />
    </div>
  );
}

/** Visual 2D/3D preview of a saved `HeadDesign` inside Library, with shortcut to Head Designer. */
export function HeadLibraryPreview({
  item,
  project,
  onOpenDesigner,
}: {
  item: LibraryItem;
  project: Project | null;
  onOpenDesigner: () => void;
}) {
  const params = useMemo(() => (item.head ? headFromItem(item, project) : null), [item, project]);
  const analysis = useMemo(() => (params ? analyseHead(params) : null), [params]);
  if (!params || !analysis) return null;
  if (typeof analysis === "string") {
    return <p className="text-xs text-fg-muted">{analysis}</p>;
  }
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <ReadoutStrip
          items={[
            { label: "focus", value: mm(params.focus_distance_m, 1) },
            { label: "baseline", value: mm(params.baseline_m, 1) },
            { label: "coverage", value: percent(analysis.stats.coverage, 0) },
            { label: "worst blur", value: px(analysis.stats.worstBlurPx, 2) },
          ]}
        />
        <Button size="sm" variant="primary" icon={<ExternalLink className="size-3.5" />} onClick={onOpenDesigner}>
          Edit in Head Designer
        </Button>
      </div>
      <div className="grid h-72 grid-cols-1 gap-3 lg:grid-cols-2">
        <div className="min-h-0 overflow-hidden rounded border border-line bg-canvas">
          <HeadView analysis={analysis} params={params} onChange={() => {}} />
        </div>
        <div className="min-h-0 overflow-hidden rounded border border-line bg-canvas">
          <RangeViews
            map={analysis.map}
            range={analysis.range}
            resolution={params.sensor.resolution}
            blurLimitPx={params.max_blur_px}
            focus={params.laser.waist_distance_m > 0 ? params.laser.waist_distance_m : null}
          />
        </div>
      </div>
    </div>
  );
}

/** Visual 3D preview of a saved `RigItem` inside Library, with shortcut to Rig Designer. */
export function RigLibraryPreview({ item, onOpenDesigner }: { item: LibraryItem; onOpenDesigner: () => void }) {
  const params = useMemo(() => (item.rig ? rigFromItem(item) : null), [item]);
  // A rig as built (library version 3) is drawn with its own units.
  const analysis = useMemo(() => (params ? analyseRig(params, item.rig) : null), [params, item.rig]);
  if (!params || !analysis) return null;
  if (typeof analysis === "string") {
    return <p className="text-xs text-fg-muted">{analysis}</p>;
  }
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <ReadoutStrip
          items={[
            { label: "cameras", value: analysis.cameras.length },
            ...(item.rig?.as_built ? [{ label: "units", value: "as built" }] : []),
            { label: "working distance", value: mm(params.working_distance_m, 0) },
            { label: "seen by 2+", value: `${(analysis.volumes.seen[1] * 1e6).toFixed(1)} cm³` },
          ]}
        />
        <Button size="sm" variant="primary" icon={<ExternalLink className="size-3.5" />} onClick={onOpenDesigner}>
          Edit in Rig Designer
        </Button>
      </div>
      <div className="h-72 overflow-hidden rounded border border-line bg-canvas">
        <RigView
          analysis={analysis}
          show={{ kind: "views", min: Math.min(2, analysis.cameras.length) }}
          selected={null}
          onSelect={() => {}}
        />
      </div>
    </div>
  );
}

export interface StationPreset {
  id: string;
  name: string;
  kind: "indirect_station" | "light_table";
  summary: string;
  description: string;
}

export const STATION_PRESETS: readonly StationPreset[] = [
  {
    id: "indirect_405",
    name: "405 nm Indirect Annular Station (PTFE Bowl)",
    kind: "indirect_station",
    summary: "r 157–295 mm · bowl rise 75 mm · wall 39 mm · baffle 71 mm · 16 sectors",
    description:
      "Calib-light concave PTFE reflector with inner matte-black baffle and outward-downward LED ring. Zero direct glare rays onto target covers; supports Uniform and 2-Shot (A/B) patterns.",
  },
  {
    id: "flat_annulus",
    name: "Flat Annular Light Table",
    kind: "light_table",
    summary: "r 125–350 mm · flat top-emitting diffuse ring",
    description: "Reference flat annular ring table at the world origin for baseline direct-illumination comparisons.",
  },
];

/** Curated Illumination Station presets with one-click Add to Scene. */
export function StationPresetsPanel({
  canAddToScene,
  onAddStation,
}: {
  canAddToScene: boolean;
  onAddStation: (kind: "indirect_station" | "light_table") => void;
}) {
  return (
    <div className="space-y-3 p-4" data-testid="station-presets">
      <div>
        <h2 className="text-sm font-medium text-fg">Calibration Illumination Stations</h2>
        <p className="text-xs text-fg-muted">
          Standard workcell lighting geometries designed in calib-light and simulated photometrically in Blender Cycles.
        </p>
      </div>
      <div className="grid gap-3 md:grid-cols-2">
        {STATION_PRESETS.map((preset) => (
          <section key={preset.id} className="flex flex-col gap-2 rounded border border-line bg-surface p-3">
            <div className="flex items-start justify-between gap-2">
              <div className="flex items-center gap-2">
                <CircleDot className="size-4 text-signal" />
                <h3 className="text-sm font-medium text-fg">{preset.name}</h3>
              </div>
            </div>
            <p className="font-mono text-[11px] text-fg-muted">{preset.summary}</p>
            <p className="text-xs text-fg-muted">{preset.description}</p>
            <div className="mt-auto pt-1">
              <Button
                size="sm"
                variant="primary"
                icon={<PackagePlus className="size-3.5" />}
                disabled={!canAddToScene}
                onClick={() => onAddStation(preset.kind)}
              >
                Add to Scene
              </Button>
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
