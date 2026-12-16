import { type TargetHousing, type TargetSpec, poleCircumferences } from "@etendue/wasm";
import { Badge, NumberInput, Section, Select, Switch } from "@vitavision/ui";
import { type ReactNode, useState } from "react";
import {
  RINGGRID_MAX_CODED_MARKERS,
  TARGET_HOUSING_OPTIONS,
  deviceSpec,
  recommendedRinggridForDevice,
  ringgridMarkerCount,
  targetFitsDevice,
} from "../scene/einkDevices";
import { type RinggridBoard, ringgridExtentM } from "../scene/ringgrid";
import { fromMm, mm, toMm, withUnit } from "../units";

/** The geometry of a target. */
type Geometry = TargetSpec["geometry"];

/** A target as calib-targets prints it. */
type PrintedTarget = Extract<Geometry, { type: "printed" }>["target"];

const DICTIONARIES = [
  "DICT_4X4_50",
  "DICT_4X4_100",
  "DICT_4X4_250",
  "DICT_4X4_1000",
  "DICT_5X5_50",
  "DICT_5X5_100",
  "DICT_5X5_250",
  "DICT_5X5_1000",
  "DICT_6X6_50",
  "DICT_6X6_100",
  "DICT_6X6_250",
  "DICT_6X6_1000",
  "DICT_7X7_50",
  "DICT_7X7_100",
  "DICT_7X7_250",
  "DICT_7X7_1000",
  "DICT_ARUCO_ORIGINAL",
];

const KINDS = [
  { value: "ringgrid", label: "Coded RingGrid" },
  { value: "chessboard", label: "Chessboard" },
  { value: "charuco", label: "ChArUco" },
  { value: "marker_board", label: "Marker board" },
  { value: "puzzle_board", label: "PuzzleBoard" },
  { value: "puzzlepole", label: "PuzzlePole (cylinder)" },
  { value: "rectangle", label: "Plain rectangle" },
];

/**
 * A marker board's three circles as calib-targets places them by default: an L on an
 * even-parity square near the centre, so each disk contrasts with its square
 * (calib-targets-print `MarkerBoardTargetSpec::default_circles`).
 */
function defaultCircles(innerRows: number, innerCols: number) {
  const j = Math.max(0, Math.floor((innerRows + 1) / 2) - 1);
  let i = Math.max(0, Math.floor((innerCols + 1) / 2) - 1);
  if ((i + j) % 2 !== 0) i = i >= 1 ? i - 1 : i + 1;
  return [
    { i, j, polarity: "white" },
    { i: i + 1, j, polarity: "black" },
    { i: i + 1, j: j + 1, polarity: "white" },
  ] as [
    { i: number; j: number; polarity: "white" },
    { i: number; j: number; polarity: "black" },
    { i: number; j: number; polarity: "white" },
  ];
}

/** A new target of `kind`, sized like `from` where that makes sense. */
function newGeometry(kind: string, square: number, housing?: TargetHousing | null): Geometry {
  const s = square;
  switch (kind) {
    case "ringgrid":
      return { type: "board", board: recommendedRinggridForDevice(housing, "fine") };
    case "chessboard":
      return { type: "printed", target: { kind, inner_rows: 6, inner_cols: 9, square_size_mm: s } };
    case "charuco":
      return {
        type: "printed",
        target: { kind, rows: 5, cols: 7, square_size_mm: s, marker_size_rel: 0.75, dictionary: "DICT_4X4_50" },
      };
    case "marker_board":
      return {
        type: "printed",
        target: { kind, inner_rows: 6, inner_cols: 9, square_size_mm: s, circles: defaultCircles(6, 9) },
      };
    case "puzzle_board":
      return { type: "printed", target: { kind, rows: 10, cols: 12, square_size_mm: s } };
    case "puzzlepole": {
      const period = poleCircumferences().find((p) => p.squares === 12) ?? poleCircumferences()[0]!;
      return {
        type: "printed",
        target: {
          kind,
          circumference_squares: period.squares,
          start_row: period.start_row,
          axial_squares: 6,
          square_size_mm: s,
        },
      };
    }
    default:
      return { type: "rectangle", width: 0.3, height: 0.2 };
  }
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <span className="self-center truncate text-xs text-fg-muted" title={label}>
        {label}
      </span>
      <div className="min-w-0">{children}</div>
    </>
  );
}

function Count({
  label,
  value,
  min,
  onChange,
}: {
  label: string;
  value: number;
  min: number;
  onChange: (v: number) => void;
}) {
  return (
    <Row label={label}>
      <NumberInput
        aria-label={label}
        value={value}
        precision={0}
        min={min}
        step={1}
        onValueChange={(v) => onChange(Math.round(v))}
      />
    </Row>
  );
}

function Size({
  label,
  value,
  unit,
  onChange,
  min = 0.01,
  max,
  precision = 2,
}: {
  label: string;
  value: number;
  unit: string;
  onChange: (v: number) => void;
  min?: number;
  max?: number;
  precision?: number;
}) {
  return (
    <Row label={label}>
      <NumberInput
        aria-label={label}
        value={value}
        unit={unit}
        precision={precision}
        min={min}
        max={max}
        step="any"
        onValueChange={onChange}
      />
    </Row>
  );
}

/** The print parameters of one printed target, editable. */
function PrintedFields({
  target,
  set: setField,
}: {
  target: PrintedTarget;
  set: (t: PrintedTarget, field: string) => void;
}) {
  // Each change names the field it sets, so a burst of edits of one field undoes together and a
  // change of another field is its own undo step.
  const set = (t: PrintedTarget) =>
    setField(
      t,
      Object.keys(t)
        .filter((k) => (t as Record<string, unknown>)[k] !== (target as Record<string, unknown>)[k])
        .join(", ")
        .replaceAll("_", " "),
    );
  const square = (
    <Size
      label="square"
      value={target.square_size_mm}
      unit="mm"
      onChange={(square_size_mm) => set({ ...target, square_size_mm })}
    />
  );
  switch (target.kind) {
    case "chessboard":
      return (
        <>
          <Count
            label="inner rows"
            value={target.inner_rows}
            min={1}
            onChange={(inner_rows) => set({ ...target, inner_rows })}
          />
          <Count
            label="inner cols"
            value={target.inner_cols}
            min={1}
            onChange={(inner_cols) => set({ ...target, inner_cols })}
          />
          {square}
        </>
      );
    case "marker_board":
      return (
        <>
          <Count
            label="inner rows"
            value={target.inner_rows}
            min={2}
            onChange={(inner_rows) =>
              set({ ...target, inner_rows, circles: defaultCircles(inner_rows, target.inner_cols) })
            }
          />
          <Count
            label="inner cols"
            value={target.inner_cols}
            min={2}
            onChange={(inner_cols) =>
              set({ ...target, inner_cols, circles: defaultCircles(target.inner_rows, inner_cols) })
            }
          />
          {square}
          <Size
            label="circle"
            value={(target.circle_diameter_rel ?? 0.5) * 100}
            unit="%"
            min={5}
            max={95}
            precision={0}
            onChange={(v) => set({ ...target, circle_diameter_rel: v / 100 })}
          />
        </>
      );
    case "charuco":
      return (
        <>
          <Count label="rows" value={target.rows} min={2} onChange={(rows) => set({ ...target, rows })} />
          <Count label="cols" value={target.cols} min={2} onChange={(cols) => set({ ...target, cols })} />
          {square}
          <Size
            label="marker"
            value={target.marker_size_rel * 100}
            unit="%"
            min={10}
            max={95}
            precision={0}
            onChange={(v) => set({ ...target, marker_size_rel: v / 100 })}
          />
          <Row label="dictionary">
            <Select
              aria-label="Dictionary"
              value={target.dictionary}
              options={DICTIONARIES.map((d) => ({ value: d, label: d }))}
              onValueChange={(dictionary) => dictionary !== "" && set({ ...target, dictionary })}
            />
          </Row>
        </>
      );
    case "puzzle_board":
      return (
        <>
          <Count label="rows" value={target.rows} min={2} onChange={(rows) => set({ ...target, rows })} />
          <Count label="cols" value={target.cols} min={2} onChange={(cols) => set({ ...target, cols })} />
          {square}
          <Count
            label="origin row"
            value={target.origin_row ?? 0}
            min={0}
            onChange={(origin_row) => set({ ...target, origin_row })}
          />
          <Count
            label="origin col"
            value={target.origin_col ?? 0}
            min={0}
            onChange={(origin_col) => set({ ...target, origin_col })}
          />
        </>
      );
    case "puzzlepole": {
      const periods = poleCircumferences();
      const key = `${target.circumference_squares}:${target.start_row}`;
      const diameter = (target.circumference_squares * target.square_size_mm) / Math.PI;
      return (
        <>
          <Row label="around">
            <Select
              aria-label="Squares around"
              value={key}
              options={periods.map((p) => ({
                value: `${p.squares}:${p.start_row}`,
                label: `${p.squares} squares`,
                note: `seam row ${p.start_row}`,
              }))}
              onValueChange={(v) => {
                const p = periods.find((x) => `${x.squares}:${x.start_row}` === v);
                if (p) set({ ...target, circumference_squares: p.squares, start_row: p.start_row });
              }}
            />
          </Row>
          <Count
            label="along"
            value={target.axial_squares}
            min={2}
            onChange={(axial_squares) => set({ ...target, axial_squares })}
          />
          {square}
          <Row label="cylinder">
            <span className="font-mono text-xs">
              ⌀ {withUnit(diameter, 1, "mm")} × {withUnit(target.axial_squares * target.square_size_mm, 0, "mm")}
            </span>
          </Row>
        </>
      );
    }
  }
}

/** Editable geometry parameters of a ringgrid `board` target. */
function RinggridFields({
  board,
  housing,
  set,
}: {
  board: RinggridBoard;
  housing?: TargetHousing | null;
  set: (b: RinggridBoard, field: string) => void;
}) {
  const [lockProportions, setLockProportions] = useState(true);
  const codingKind = (board.coding ?? "coded") === "coded" ? "coded" : "plain";
  const markerCount = ringgridMarkerCount(board);
  const exceedsCodebook = codingKind === "coded" && markerCount > RINGGRID_MAX_CODED_MARKERS;

  const updatePitch = (nextPitchMm: number) => {
    const nextPitchM = fromMm(nextPitchMm);
    if (lockProportions && board.pitch_m > 0) {
      const k = nextPitchM / board.pitch_m;
      set(
        {
          ...board,
          pitch_m: nextPitchM,
          marker_outer_radius_m: Number((board.marker_outer_radius_m * k).toFixed(6)),
          marker_inner_radius_m: Number((board.marker_inner_radius_m * k).toFixed(6)),
          marker_ring_width_m: Number(((board.marker_ring_width_m ?? board.pitch_m * 0.144) * k).toFixed(6)),
        },
        "pitch",
      );
    } else {
      set({ ...board, pitch_m: nextPitchM }, "pitch");
    }
  };

  return (
    <>
      <Row label="lattice">
        <Select
          aria-label="Lattice"
          value={board.lattice ?? "hex"}
          options={[
            { value: "hex", label: "Hexagonal" },
            { value: "rect", label: "Rectangular" },
          ]}
          onValueChange={(v) => (v === "hex" || v === "rect") && set({ ...board, lattice: v }, "lattice")}
        />
      </Row>
      <Row label="coding">
        <Select
          aria-label="Coding"
          value={codingKind}
          options={[
            { value: "coded", label: "Coded (16-sector)" },
            { value: "plain", label: "Plain + origin dots" },
          ]}
          onValueChange={(v) =>
            set({ ...board, coding: v === "coded" ? "coded" : { plain: { origin_dots: true } } }, "coding")
          }
        />
      </Row>
      <Row label="markers">
        <div className="flex flex-wrap items-center gap-1.5 font-mono text-xs">
          <span>{markerCount} pts</span>
          {codingKind === "coded" && (
            <Badge tone={exceedsCodebook ? "defect" : "info"}>
              {exceedsCodebook
                ? `exceeds ${RINGGRID_MAX_CODED_MARKERS} codebook`
                : `codebook ≤ ${RINGGRID_MAX_CODED_MARKERS}`}
            </Badge>
          )}
        </div>
      </Row>
      <Count label="rows" value={board.rows} min={2} onChange={(rows) => set({ ...board, rows }, "rows")} />
      <Count
        label="cols"
        value={board.long_row_cols}
        min={2}
        onChange={(long_row_cols) => set({ ...board, long_row_cols }, "long row cols")}
      />
      <Size label="pitch" value={toMm(board.pitch_m)} unit="mm" min={0.5} precision={3} onChange={updatePitch} />
      <Row label="scale lock">
        <div className="flex items-center justify-between gap-2">
          <Switch checked={lockProportions} onCheckedChange={setLockProportions} label="Lock" />
          <button
            type="button"
            className="rounded border border-line bg-surface px-1.5 py-0.5 text-[11px] text-fg-muted hover:bg-surface-2 hover:text-fg"
            onClick={() =>
              set(
                {
                  ...board,
                  marker_outer_radius_m: Number((board.pitch_m * 0.6).toFixed(6)),
                  marker_inner_radius_m: Number((board.pitch_m * 0.4).toFixed(6)),
                  marker_ring_width_m: Number((board.pitch_m * 0.144).toFixed(6)),
                },
                "scale radii",
              )
            }
          >
            Scale radii (0.6/0.4)
          </button>
        </div>
      </Row>
      <Size
        label="outer r"
        value={toMm(board.marker_outer_radius_m)}
        unit="mm"
        min={0.2}
        precision={3}
        onChange={(v) => set({ ...board, marker_outer_radius_m: fromMm(v) }, "outer radius")}
      />
      <Size
        label="inner r"
        value={toMm(board.marker_inner_radius_m)}
        unit="mm"
        min={0.1}
        precision={3}
        onChange={(v) => set({ ...board, marker_inner_radius_m: fromMm(v) }, "inner radius")}
      />
      {codingKind === "coded" && (
        <Size
          label="ring w"
          value={toMm(board.marker_ring_width_m ?? 0)}
          unit="mm"
          min={0.05}
          precision={3}
          onChange={(v) => set({ ...board, marker_ring_width_m: fromMm(v) }, "ring width")}
        />
      )}
      <Row label="fit preset">
        <div className="flex flex-wrap gap-1.5">
          {[
            { label: "Coarse (8.0 mm)", profile: "coarse" as const },
            { label: "Standard (6.8 mm)", profile: "standard" as const },
            { label: "Dense (6.0 mm)", profile: "dense" as const },
            { label: "Fine (4.0 mm)", profile: "fine" as const },
          ].map((p) => (
            <button
              key={p.profile}
              type="button"
              className="rounded border border-line bg-surface px-2 py-0.5 text-xs text-fg hover:bg-surface-2"
              onClick={() => set(recommendedRinggridForDevice(housing, p.profile), `preset ${p.profile}`)}
            >
              {p.label}
            </button>
          ))}
        </div>
      </Row>
    </>
  );
}

/**
 * A target's housing, kind and parameters: any calib-targets target (as printed, millimetres), a
 * ring grid, or a plain rectangle. Changing the kind starts from that kind's defaults at the same
 * square size (a ring grid: from one that fills the housing's display).
 */
export function TargetEditor({
  target,
  extent,
  set,
}: {
  target: TargetSpec;
  extent: [number, number] | undefined;
  /** Apply a change of `field`; `null` for a read-only view. */
  set: ((t: TargetSpec, field: string) => void) | null;
}) {
  const g = target.geometry;
  const kind =
    g.type === "printed"
      ? g.target.kind
      : g.type === "rectangle"
        ? "rectangle"
        : g.type === "board" && g.board.kind === "ringgrid"
          ? "ringgrid"
          : null;
  const square =
    g.type === "printed"
      ? g.target.square_size_mm
      : g.type === "board" && "square_size_m" in g.board
        ? g.board.square_size_m * 1000
        : 25;
  const resolvedExtent =
    extent ?? (g.type === "board" && g.board.kind === "ringgrid" ? ringgridExtentM(g.board) : undefined);
  const dev = deviceSpec(target.housing);
  const fit = targetFitsDevice(resolvedExtent, target.housing);
  const setGeometry = (geometry: Geometry, field: string) => set?.({ ...target, geometry }, field);
  let fields: ReactNode = null;
  if (g.type === "printed" && set) {
    fields = <PrintedFields target={g.target} set={(t, field) => setGeometry({ type: "printed", target: t }, field)} />;
  } else if (g.type === "board" && g.board.kind === "ringgrid" && set) {
    fields = (
      <RinggridFields
        board={g.board}
        housing={target.housing ?? null}
        set={(board, field) => setGeometry({ type: "board", board }, field)}
      />
    );
  } else if (g.type === "rectangle" && set) {
    fields = (
      <>
        <Size
          label="width"
          value={g.width * 1000}
          unit="mm"
          precision={1}
          onChange={(v) => setGeometry({ ...g, width: v / 1000 }, "width")}
        />
        <Size
          label="height"
          value={g.height * 1000}
          unit="mm"
          precision={1}
          onChange={(v) => setGeometry({ ...g, height: v / 1000 }, "height")}
        />
      </>
    );
  } else if (g.type === "board") {
    fields = (
      <Row label="layout">
        <span className="font-mono text-xs">
          {Object.entries(g.board)
            .map(([key, v]) => `${key} ${String(v)}`)
            .join(", ")}
        </span>
      </Row>
    );
  }
  return (
    <Section title="Target">
      <div className="grid grid-cols-[minmax(4.5rem,auto)_1fr] gap-x-3 gap-y-1.5">
        <Row label="device">
          {set ? (
            <Select
              aria-label="Target device housing"
              value={target.housing ?? "plate"}
              options={TARGET_HOUSING_OPTIONS}
              onValueChange={(v) => {
                if (v === "plate") {
                  const { housing: _, ...rest } = target;
                  set(rest, "housing");
                } else {
                  set({ ...target, housing: v as TargetHousing }, "housing");
                }
              }}
            />
          ) : (
            <span className="font-mono text-xs">{dev.label}</span>
          )}
        </Row>
        {dev.id !== "plate" && (
          <Row label="display">
            <div className="flex flex-col gap-0.5 text-xs">
              <span className="font-mono text-fg">
                {withUnit(dev.activeWidthMm, 1, "mm")} × {withUnit(dev.activeHeightMm, 1, "mm")} ({dev.resolution[0]} ×{" "}
                {dev.resolution[1]}, {dev.dpi} DPI)
              </span>
              {fit.marginMm && (
                <span className={fit.fits ? "text-normal" : "text-warn"}>
                  {fit.fits
                    ? `Fits the display (margin ${withUnit(Math.min(...fit.marginMm), 1, "mm")})`
                    : `Larger than the display (by ${withUnit(-Math.min(...fit.marginMm), 1, "mm")})`}
                </span>
              )}
            </div>
          </Row>
        )}
        <Row label="kind">
          {set ? (
            <Select
              aria-label="Target kind"
              value={kind ?? ""}
              placeholder={g.type === "board" ? `${g.board.kind} (dataset board)` : undefined}
              options={KINDS}
              onValueChange={(k) =>
                k !== "" && k !== kind && setGeometry(newGeometry(k, square, target.housing), "kind")
              }
            />
          ) : (
            <span className="font-mono text-xs">{kind ?? (g.type === "board" ? g.board.kind : "")}</span>
          )}
        </Row>
        {fields}
        {resolvedExtent && (
          <Row label="extent">
            <span className="font-mono text-xs">
              {(resolvedExtent[0] * 1000).toFixed(1)} × {mm(resolvedExtent[1], 1)}
            </span>
          </Row>
        )}
      </div>
    </Section>
  );
}
