/**
 * The replay cell's light table, lens and exposure, and sensor (P24e): the document's fields in
 * the studio's display units (mm, µm, ms; stored in m and s).
 */

import { Checkbox, SegmentedControl } from "@vitavision/ui";

import type { Project } from "../../io/project";
import { Fold } from "../../panels/controls/Fold";
import { Pick } from "../../panels/controls/Library";
import { fromMm, fromMs, fromUm, mm, toMm, toMs, toUm, um, withUnit } from "../../units";
import { type CellField, DEFAULT_FILL, type PhotometricCell, type SensorPart, TABLE_DEFAULTS } from "./cell";
import { clearOptics, exposureOf, sensorOfItem, setExposure, setOptics, setSensor, setTable } from "./edit";
import { Grid, NumRow, Row } from "./Rows";

export interface FoldProps {
  cell: PhotometricCell;
  /** Apply an edit; `null`: read-only (a replay in flight). */
  onCell: ((cell: PhotometricCell) => void) | null;
  problems: Partial<Record<CellField, string>>;
}

const keep = () => {};

export function TableFold({ cell, onCell, problems }: FoldProps) {
  const t = cell.table;
  const inner = t.inner_radius_m ?? TABLE_DEFAULTS.inner_radius_m;
  const outer = t.outer_radius_m ?? TABLE_DEFAULTS.outer_radius_m;
  const set = onCell ?? keep;
  const disabled = onCell === null;
  const placement = t.placement ?? "auto";
  const kindType = t.kind?.type ?? "flat_annulus";
  const setKindType = (type: "flat_annulus" | "direct_ring" | "indirect_annular") => {
    if (type === "flat_annulus") {
      const nextTable = { ...t };
      delete nextTable.kind;
      set({ ...cell, table: nextTable });
    } else if (type === "direct_ring") {
      set(setTable(cell, { kind: { type: "direct_ring", band_half_width_m: 0.008 } }));
    } else {
      set(
        setTable(cell, {
          kind: {
            type: "indirect_annular",
            bowl_rise_m: 0.075,
            side_wall_height_m: 0.039,
            baffle_height_m: 0.071,
            reflector_albedo: 0.955,
          },
        }),
      );
    }
  };
  const setSectors = (weights: number[] | null) => {
    if (t.kind?.type !== "indirect_annular") return;
    set(setTable(cell, { kind: { ...t.kind, sector_weights: weights } }));
  };
  const SHOT_A = [1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0];
  const SHOT_B = [0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1, 0, 0, 1, 1];
  const kindLabel = kindType === "indirect_annular" ? "PTFE bowl" : kindType === "direct_ring" ? "Direct ring" : "Flat";
  return (
    <Fold
      title="Light table"
      summary={`${kindLabel} · ${toMm(inner).toFixed(0)}–${mm(outer, 0)} · ${withUnit(t.power_w, 1, "W")}`}
      testId="cell-table"
    >
      <Grid>
        <Row label="station geometry">
          <SegmentedControl
            aria-label="Station geometry"
            size="sm"
            value={kindType}
            disabled={disabled}
            options={[
              { value: "flat_annulus", label: "Flat" },
              { value: "direct_ring", label: "Direct" },
              { value: "indirect_annular", label: "Indirect" },
            ]}
            onValueChange={(v) => setKindType(v as "flat_annulus" | "direct_ring" | "indirect_annular")}
          />
        </Row>
        {t.kind?.type === "indirect_annular" && (
          <Row label="16-sector shot">
            <div className="flex flex-wrap gap-1">
              <button
                type="button"
                disabled={disabled}
                onClick={() => setSectors(null)}
                className={`rounded border px-2 py-0.5 text-[11px] ${
                  !t.kind.sector_weights ? "border-signal bg-signal/15 text-fg" : "border-line text-fg-muted"
                }`}
              >
                Uniform
              </button>
              <button
                type="button"
                disabled={disabled}
                onClick={() => setSectors(SHOT_A)}
                className={`rounded border px-2 py-0.5 text-[11px] ${
                  t.kind.sector_weights?.[0] === 1 && t.kind.sector_weights?.[2] === 0
                    ? "border-signal bg-signal/15 text-fg"
                    : "border-line text-fg-muted"
                }`}
              >
                Shot A
              </button>
              <button
                type="button"
                disabled={disabled}
                onClick={() => setSectors(SHOT_B)}
                className={`rounded border px-2 py-0.5 text-[11px] ${
                  t.kind.sector_weights?.[0] === 0 && t.kind.sector_weights?.[2] === 1
                    ? "border-signal bg-signal/15 text-fg"
                    : "border-line text-fg-muted"
                }`}
              >
                Shot B
              </button>
            </div>
          </Row>
        )}
        <NumRow
          label="inner radius"
          title="The table's inner radius"
          value={inner}
          to={toMm}
          from={fromMm}
          unit="mm"
          precision={0}
          min={0}
          disabled={disabled}
          error={problems.inner}
          onChange={(v) => set(setTable(cell, { inner_radius_m: v }))}
        />
        <NumRow
          label="outer radius"
          title="The table's outer radius"
          value={outer}
          to={toMm}
          from={fromMm}
          unit="mm"
          precision={0}
          min={0}
          disabled={disabled}
          error={problems.outer}
          onChange={(v) => set(setTable(cell, { outer_radius_m: v }))}
        />
        <NumRow
          label="power"
          title="The table's total radiant power (0: off)"
          value={t.power_w}
          unit="W"
          precision={2}
          min={0}
          disabled={disabled}
          error={problems.power}
          onChange={(power_w) => set(setTable(cell, { power_w }))}
        />
        <NumRow
          label="ambient"
          title="Radiance of a uniform white environment, W/(m²·sr) (0: the table alone)"
          value={cell.ambient_radiance ?? 0}
          unit="W/m²sr"
          precision={2}
          min={0}
          disabled={disabled}
          error={problems.ambient}
          onChange={(ambient_radiance) => set({ ...cell, ambient_radiance })}
        />
        <Row label="placement">
          <span className="text-xs" data-testid="cell-placement">
            {placement === "auto"
              ? "auto"
              : `fixed in the ${placement.frame === "base" ? "robot base" : "rig"} frame (as the file gives it)`}
          </span>
        </Row>
      </Grid>
      {placement === "auto" && (
        <p className="text-[11px] text-fg-muted">
          Auto: an eye-to-hand rig looks up through the table's hole (the cameras' pupils at its centre); eye-in-hand,
          the table sits on the rig.
        </p>
      )}
    </Fold>
  );
}

export function LensFold({ cell, onCell, problems }: FoldProps) {
  const set = onCell ?? keep;
  const disabled = onCell === null;
  const o = cell.optics;
  const e = cell.exposure;
  const summary = `${withUnit(cell.wavelength_nm, 0, "nm")} · f/${o.f_number} · ${e.type === "auto" ? "auto" : `${withUnit(toMs(e.exposure_s), 2, "ms")}`}`;
  return (
    <Fold title="Lens and exposure" summary={summary} testId="cell-lens">
      <Grid>
        <NumRow
          label="wavelength"
          title="The wavelength the cell is lit at"
          value={cell.wavelength_nm}
          unit="nm"
          precision={0}
          min={1}
          disabled={disabled}
          error={problems.wavelength}
          onChange={(wavelength_nm) => set({ ...cell, wavelength_nm })}
        />
        <NumRow
          label="f-number"
          value={o.f_number}
          precision={1}
          min={0}
          disabled={disabled}
          error={problems.fNumber}
          onChange={(f_number) => set(setOptics(cell, { f_number }))}
        />
        <NumRow
          label="transmission"
          title="The lens's transmission, in (0, 1]"
          value={cell.lens_transmission ?? 1}
          precision={2}
          min={0}
          max={1}
          disabled={disabled}
          error={problems.transmission}
          onChange={(lens_transmission) => set({ ...cell, lens_transmission })}
        />
        <Row label="focus" title="Distance from the image plane to the plane in focus" error={problems.focus}>
          <div className="flex items-center gap-2">
            <Checkbox
              label="from the views"
              checked={o.focus_distance_m == null}
              disabled={disabled}
              onCheckedChange={(on) =>
                set(on ? clearOptics(cell, "focus_distance_m") : setOptics(cell, { focus_distance_m: 0.5 }))
              }
            />
          </div>
        </Row>
        {o.focus_distance_m != null && (
          <NumRow
            label="focus distance"
            value={o.focus_distance_m}
            unit="m"
            precision={3}
            min={0}
            disabled={disabled}
            onChange={(focus_distance_m) => set(setOptics(cell, { focus_distance_m }))}
          />
        )}
        <Row label="pixel pitch" title="The cameras' pixel pitch, when it is not the sensor's" error={problems.pitch}>
          <Checkbox
            label="the sensor's"
            checked={o.pixel_pitch_m == null}
            disabled={disabled}
            onCheckedChange={(on) =>
              set(on ? clearOptics(cell, "pixel_pitch_m") : setOptics(cell, { pixel_pitch_m: 0.000005 }))
            }
          />
        </Row>
        {o.pixel_pitch_m != null && (
          <NumRow
            label="cameras' pitch"
            value={o.pixel_pitch_m}
            to={toUm}
            from={fromUm}
            unit="µm"
            precision={2}
            min={0}
            disabled={disabled}
            onChange={(pixel_pitch_m) => set(setOptics(cell, { pixel_pitch_m }))}
          />
        )}
        <Row label="exposure">
          <SegmentedControl
            aria-label="Exposure"
            size="sm"
            value={e.type}
            disabled={disabled}
            options={[
              { value: "auto", label: "Auto (fill)" },
              { value: "fixed", label: "Fixed" },
            ]}
            onValueChange={(v) => (v === "auto" || v === "fixed") && set(exposureOf(cell, v))}
          />
        </Row>
        {e.type === "fixed" ? (
          <NumRow
            label="exposure time"
            value={e.exposure_s}
            to={toMs}
            from={fromMs}
            unit="ms"
            precision={3}
            min={0}
            disabled={disabled}
            error={problems.exposure}
            onChange={(exposure_s) => set(setExposure(cell, { type: "fixed", exposure_s }))}
          />
        ) : (
          <>
            <NumRow
              label="fill"
              title="Share of the full well the brightest paper reaches, in (0, 1]"
              value={e.fill ?? DEFAULT_FILL}
              precision={2}
              min={0}
              max={1}
              disabled={disabled}
              error={problems.fill}
              onChange={(fill) => set(setExposure(cell, { ...e, fill }))}
            />
            <NumRow
              label="shortest"
              value={e.min_s}
              to={toMs}
              from={fromMs}
              unit="ms"
              precision={3}
              min={0}
              disabled={disabled}
              onChange={(min_s) => set(setExposure(cell, { ...e, min_s }))}
            />
            <NumRow
              label="longest"
              value={e.max_s}
              to={toMs}
              from={fromMs}
              unit="ms"
              precision={3}
              min={0}
              disabled={disabled}
              error={problems.exposureRange}
              onChange={(max_s) => set(setExposure(cell, { ...e, max_s }))}
            />
          </>
        )}
      </Grid>
    </Fold>
  );
}

/** The sensor: a library part copied in, or its fields; a sensor file the cell names is shown as read. */
export function SensorFold({
  cell,
  onCell,
  problems,
  sensor,
  project,
}: FoldProps & {
  /** The sensor as given or read (`undefined` while reading, `null` when it does not read here). */
  sensor: SensorPart | null | undefined;
  project: Project | null;
}) {
  const set = onCell ?? keep;
  const disabled = onCell === null;
  const file = typeof cell.sensor === "string" ? cell.sensor : null;
  const lib = (ref: string) => project?.library.get(ref);
  const edit = (patch: Partial<SensorPart>) => sensor && set(setSensor(cell, { ...sensor, ...patch }));
  const current = file ?? (sensor ? `${um(sensor.pixel_pitch_m, 2)} · ${sensor.resolution.join(" × ")}` : "inline");
  return (
    <Fold title="Sensor" summary={sensor ? um(sensor.pixel_pitch_m, 2) : file} testId="cell-sensor">
      <Grid>
        {!disabled && (
          <div className="col-span-2 grid grid-cols-[3.25rem_minmax(0,1fr)] items-center gap-x-2">
            <Pick
              label="library"
              project={project}
              kind="sensor"
              current={current}
              onPick={(ref) => {
                const item = lib(ref);
                const part = item ? sensorOfItem(item) : null;
                if (part) set(setSensor(cell, part));
              }}
            />
          </div>
        )}
        {file !== null && (
          <p className="col-span-2 text-[11px] text-fg-muted" data-testid="cell-sensor-file">
            {sensor === undefined
              ? `Reading ${file}…`
              : sensor === null
                ? `${file}: read when the replay runs.`
                : `From ${file}; an edit copies it into the cell.`}
          </p>
        )}
        {sensor && (
          <>
            <NumRow
              label="pixel pitch"
              value={sensor.pixel_pitch_m}
              to={toUm}
              from={fromUm}
              unit="µm"
              precision={2}
              min={0}
              disabled={disabled}
              error={problems.sensorPitch}
              onChange={(pixel_pitch_m) => edit({ pixel_pitch_m })}
            />
            <NumRow
              label="full well"
              value={sensor.well_depth_e ?? 0}
              unit="e⁻"
              precision={0}
              min={0}
              disabled={disabled}
              onChange={(well_depth_e) => edit({ well_depth_e })}
            />
            <NumRow
              label="read noise"
              value={sensor.read_noise_e ?? 0}
              unit="e⁻"
              precision={1}
              min={0}
              disabled={disabled}
              onChange={(read_noise_e) => edit({ read_noise_e })}
            />
            <NumRow
              label="peak QE"
              value={sensor.peak_qe ?? 0}
              precision={2}
              min={0}
              max={1}
              disabled={disabled}
              onChange={(peak_qe) => edit({ peak_qe })}
            />
            <NumRow
              label="dark current"
              value={sensor.dark_current_e_per_s ?? 0}
              unit="e⁻/s"
              precision={1}
              min={0}
              disabled={disabled}
              onChange={(dark_current_e_per_s) => edit({ dark_current_e_per_s })}
            />
            <Row label="resolution" error={problems.resolution}>
              <span className="font-mono text-xs tabular-nums">{sensor.resolution.join(" × ")}</span>
            </Row>
          </>
        )}
      </Grid>
      <p className="text-[11px] text-fg-muted">
        The cameras keep their calibrated models and image sizes; the sensor gives the pixel pitch (unless the lens
        overrides it), the full well, the noise and the quantum efficiency at the cell's wavelength.
      </p>
    </Fold>
  );
}
