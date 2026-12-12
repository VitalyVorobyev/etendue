/**
 * The replay cell's target and surface, and its render and calibration settings (P24e).
 */

import { Button, Select, Switch } from "@vitavision/ui";

import { type Project, itemsOf } from "../../io/project";
import type { CoverModel } from "../../kernel/replay";
import { Fold } from "../../panels/controls/Fold";
import { SurfaceFields } from "../../panels/SurfaceEditor";
import { DEFAULT_SURFACE } from "../../scene/edit";
import { mm } from "../../units";
import { RENDER_DEFAULTS, type SurfaceSpec, coverModelRefusal, defaultCoverModel, libraryRef } from "./cell";
import { setRender, setSurface, surfaceOfItem } from "./edit";
import type { FoldProps } from "./CellFolds";
import { Grid, NumRow, Row } from "./Rows";

const keep = () => {};
const CUSTOM = "__custom";
const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** The library's targets with a surface: the surface presets. */
function presets(project: Project | null): { ref: string; name: string; surface: SurfaceSpec }[] {
  if (!project) return [];
  return itemsOf(project, "target").flatMap(([ref, item]) => {
    const surface = surfaceOfItem(item);
    return surface ? [{ ref, name: item.name, surface }] : [];
  });
}

export function TargetFold({
  cell,
  onCell,
  problems,
  surface,
  project,
}: FoldProps & {
  /** The surface as given or read (`undefined` while reading, `null` when it does not read here). */
  surface: SurfaceSpec | null | undefined;
  project: Project | null;
}) {
  const set = onCell ?? keep;
  const disabled = onCell === null;
  const file = typeof cell.surface === "string" ? cell.surface : null;
  const list = presets(project);
  const fileRef = file ? libraryRef(file) : null;
  const preset =
    list.find((p) => p.ref === fileRef)?.ref ?? (surface ? list.find((p) => same(p.surface, surface))?.ref : undefined);
  const target = cell.target ?? "as_captured";
  const cover = surface?.cover ?? null;
  const presetName = preset ? (list.find((p) => p.ref === preset)?.name ?? preset) : "Custom";
  const summary = `${preset ? presetName : "custom"}${cover ? ` · cover ${mm(cover.thickness_m, 1)}` : ""}`;
  return (
    <Fold title="Target and surface" summary={summary} testId="cell-target">
      <Grid>
        <Row label="print">
          <span className="text-xs" data-testid="cell-print">
            {target === "as_captured" ? "as captured" : `its own ${target.type} (as the file gives it)`}
          </span>
        </Row>
        <p className="col-span-2 text-[11px] text-fg-muted">
          As captured: the dataset's own board, where the calibration put it. The studio has no editor for a cell's own
          print (a calibration-rs board); a cell file that has one keeps it.
        </p>
        <Row label="surface">
          <div className="min-w-0" title={presetName}>
            <Select
              aria-label="Surface preset"
              className="min-w-0 [&>span]:truncate [&>span]:whitespace-nowrap"
              value={preset ?? CUSTOM}
              disabled={disabled}
              options={[
                ...(preset ? [] : [{ value: CUSTOM, label: "Custom" }]),
                ...list.map((p) => ({ value: p.ref, label: p.name })),
              ]}
              onValueChange={(ref) => {
                const p = list.find((x) => x.ref === ref);
                if (p) set(setSurface(cell, p.surface));
              }}
            />
          </div>
        </Row>
      </Grid>
      {file !== null && (
        <p className="text-[11px] text-fg-muted" data-testid="cell-surface-file">
          {surface === undefined
            ? `Reading ${file}…`
            : surface === null
              ? `${file}: read when the replay runs.`
              : `From ${file}; an edit copies it into the cell.`}
        </p>
      )}
      {surface ? (
        <SurfaceFields surface={surface} put={disabled ? null : (next) => set(setSurface(cell, next ?? surface))} />
      ) : (
        surface === null &&
        !disabled && (
          <Button size="sm" variant="ghost" onClick={() => set(setSurface(cell, DEFAULT_SURFACE))}>
            Give the surface here
          </Button>
        )
      )}
      {(problems.white || problems.black || problems.cover) && (
        <p role="alert" className="text-[11px] text-defect">
          {[problems.white, problems.black, problems.cover].filter(Boolean).join(" ")}
        </p>
      )}
    </Fold>
  );
}

/** The cover model's choices, each refused as the CLI refuses it. */
export function coverOptions(hasCover: boolean | null, topology: string | null) {
  const fallback = defaultCoverModel(hasCover ?? false);
  return [
    { value: "default", label: `Default (${hasCover === null ? "the cell's" : fallback})` },
    ...(["none", "stated", "estimate"] as const).map((m) => {
      const why = topology === null ? null : coverModelRefusal(m, hasCover, topology);
      return { value: m, label: m, ...(why ? { disabled: true, note: why } : {}) };
    }),
  ];
}

export function RenderFold({
  cell,
  onCell,
  problems,
  cpu,
  onCpu,
  coverModel,
  onCoverModel,
  coverRefusal,
  hasCover,
  topology,
}: FoldProps & {
  cpu: boolean;
  onCpu: (cpu: boolean) => void;
  coverModel: CoverModel | null;
  onCoverModel: (m: CoverModel | null) => void;
  /** Why the cover model in effect is refused, if it is. */
  coverRefusal: string | null;
  hasCover: boolean | null;
  topology: string | null;
}) {
  const set = onCell ?? keep;
  const disabled = onCell === null;
  const r = cell.render ?? {};
  const noise = r.noise ?? RENDER_DEFAULTS.noise;
  const samples = r.samples ?? RENDER_DEFAULTS.samples;
  return (
    <Fold
      title="Render and calibration"
      summary={`${samples} samples · noise ${noise}${cpu ? " · CPU" : ""}`}
      testId="cell-render"
    >
      <Grid>
        <NumRow
          label="samples"
          title="Cycles samples per pixel"
          value={samples}
          integer
          min={1}
          disabled={disabled}
          error={problems.samples}
          onChange={(v) => set(setRender(cell, { samples: v }))}
        />
        <NumRow
          label="bit depth"
          value={r.bits ?? RENDER_DEFAULTS.bits}
          integer
          min={1}
          max={16}
          disabled={disabled}
          error={problems.bits}
          onChange={(bits) => set(setRender(cell, { bits }))}
        />
        <Row label="cover model" error={coverRefusal ?? undefined}>
          <Select
            aria-label="Cover model"
            value={coverModel ?? "default"}
            disabled={disabled}
            options={coverOptions(hasCover, topology)}
            onValueChange={(v) => onCoverModel(v === "none" || v === "stated" || v === "estimate" ? v : null)}
          />
        </Row>
      </Grid>
      <Switch
        checked={noise === "on"}
        disabled={disabled}
        onCheckedChange={(on) => set(setRender(cell, { noise: on ? "on" : "off" }))}
        label="Sensor noise"
        description="Shot, dark and read noise; off, a noise-free linear sensor (the closure check, G24.4)."
      />
      <Switch
        checked={cpu}
        disabled={disabled}
        onCheckedChange={onCpu}
        label="Render on the CPU"
        description="Bit-exact between runs, and slower."
      />
    </Fold>
  );
}
