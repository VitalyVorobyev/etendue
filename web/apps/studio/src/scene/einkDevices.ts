import type { TargetHousing } from "@etendue/wasm";

/**
 * What a target is housed in (`TargetHousing`), for the studio's drawing and its fit check: an
 * e-paper reader's body and display, or a plate. The display sizes follow from the resolution and
 * the pixel density; the body sizes are the makers' published ones; where the display sits in the
 * body and the buttons are approximate, for the drawing only.
 */
export interface EinkDeviceSpec {
  id: TargetHousing;
  label: string;
  shortLabel: string;
  diagonalIn: number;
  bodyWidthMm: number;
  bodyHeightMm: number;
  bodyThicknessMm: number;
  activeWidthMm: number;
  activeHeightMm: number;
  resolution: [number, number];
  dpi: number;
  buttonLayout: "side_bar" | "chin_bar" | "ergo_grip" | "none";
  /** Bezel center offset from body geometric center to active display center `[dx, dy]` in mm. */
  activeOffsetMm: [number, number];
  bodyColor: number;
  bezelColor: number;
}

export const EINK_DEVICES = {
  pocketbook_inkpad_lite: {
    id: "pocketbook_inkpad_lite",
    label: 'PocketBook InkPad Lite (9.7")',
    shortLabel: 'InkPad Lite 9.7"',
    diagonalIn: 9.7,
    bodyWidthMm: 173.0,
    bodyHeightMm: 236.2,
    bodyThicknessMm: 7.9,
    activeWidthMm: 139.7,
    activeHeightMm: 203.2,
    resolution: [825, 1200],
    dpi: 150,
    buttonLayout: "side_bar",
    activeOffsetMm: [-6.0, 0],
    bodyColor: 0x3f434a,
    bezelColor: 0x22262c,
  },
  pocketbook_inkpad4: {
    id: "pocketbook_inkpad4",
    label: 'PocketBook InkPad 4 (7.8")',
    shortLabel: 'InkPad 4 7.8"',
    diagonalIn: 7.8,
    bodyWidthMm: 134.0,
    bodyHeightMm: 189.5,
    bodyThicknessMm: 7.95,
    activeWidthMm: 118.9,
    activeHeightMm: 158.5,
    resolution: [1404, 1872],
    dpi: 300,
    buttonLayout: "chin_bar",
    activeOffsetMm: [0, 8.5],
    bodyColor: 0x26292e,
    bezelColor: 0x16181c,
  },
  pocketbook_era: {
    id: "pocketbook_era",
    label: 'PocketBook Era (7.0")',
    shortLabel: 'Era 7.0"',
    diagonalIn: 7.0,
    bodyWidthMm: 134.3,
    bodyHeightMm: 155.0,
    bodyThicknessMm: 7.9,
    activeWidthMm: 107.0,
    activeHeightMm: 142.2,
    resolution: [1264, 1680],
    dpi: 300,
    buttonLayout: "ergo_grip",
    activeOffsetMm: [-9.5, 0],
    bodyColor: 0x3b3531,
    bezelColor: 0x191b1e,
  },
  pocketbook_verse_pro: {
    id: "pocketbook_verse_pro",
    label: 'PocketBook Verse Pro (6.0")',
    shortLabel: 'Verse Pro 6.0"',
    diagonalIn: 6.0,
    bodyWidthMm: 108.0,
    bodyHeightMm: 156.0,
    bodyThicknessMm: 7.6,
    activeWidthMm: 90.8,
    activeHeightMm: 122.6,
    resolution: [1072, 1448],
    dpi: 300,
    buttonLayout: "chin_bar",
    activeOffsetMm: [0, 9.5],
    bodyColor: 0x2a313b,
    bezelColor: 0x171a1f,
  },
  plate: {
    id: "plate",
    label: "Machined calibration plate",
    shortLabel: "Plate",
    diagonalIn: 0,
    bodyWidthMm: 0,
    bodyHeightMm: 0,
    bodyThicknessMm: 8.0,
    activeWidthMm: 0,
    activeHeightMm: 0,
    resolution: [0, 0],
    dpi: 0,
    buttonLayout: "none",
    activeOffsetMm: [0, 0],
    bodyColor: 0x282d35,
    bezelColor: 0x94a3b8,
  },
} satisfies Record<TargetHousing, EinkDeviceSpec>;

export const TARGET_HOUSING_OPTIONS: { value: TargetHousing; label: string }[] = [
  { value: "pocketbook_inkpad_lite", label: EINK_DEVICES.pocketbook_inkpad_lite.label },
  { value: "pocketbook_inkpad4", label: EINK_DEVICES.pocketbook_inkpad4.label },
  { value: "pocketbook_era", label: EINK_DEVICES.pocketbook_era.label },
  { value: "pocketbook_verse_pro", label: EINK_DEVICES.pocketbook_verse_pro.label },
  { value: "plate", label: EINK_DEVICES.plate.label },
];

export function deviceSpec(housing?: TargetHousing | null): EinkDeviceSpec {
  return (housing ? EINK_DEVICES[housing] : undefined) ?? EINK_DEVICES.plate;
}

/** Check whether a target extent `[width_m, height_m]` fits inside the device active E-Ink panel. */
export function targetFitsDevice(
  extent: readonly [number, number] | undefined,
  housing?: TargetHousing | null,
): {
  fits: boolean;
  marginMm: [number, number] | null;
} {
  if (!extent || !housing || housing === "plate") return { fits: true, marginMm: null };
  const dev = deviceSpec(housing);
  const mx = dev.activeWidthMm - extent[0] * 1000;
  const my = dev.activeHeightMm - extent[1] * 1000;
  return { fits: mx >= -0.5 && my >= -0.5, marginMm: [mx, my] };
}

export type RinggridBoardPreset = {
  kind: "ringgrid";
  pitch_m: number;
  rows: number;
  long_row_cols: number;
  marker_outer_radius_m: number;
  marker_inner_radius_m: number;
  marker_ring_width_m: number;
  lattice: "hex" | "rect";
  coding: "coded";
};

export const RINGGRID_MAX_CODED_MARKERS = 893;

/** How many markers ringgrid lays out (`etendue-synth::ringgrid::preview_layout`'s rule). */
export function ringgridMarkerCount(board: {
  rows: number;
  long_row_cols: number;
  lattice?: string | undefined;
}): number {
  const rows = Math.max(0, Math.round(board.rows));
  const cols = Math.max(0, Math.round(board.long_row_cols));
  if (board.lattice === "rect") return rows * cols;
  const rowMid = Math.floor(rows / 2);
  let total = 0;
  for (let rowIdx = 0; rowIdx < rows; rowIdx++) {
    const r = rowIdx - rowMid;
    const nCols = rows === 1 || ((r + cols - 1) & 1) === 0 ? cols : Math.max(0, cols - 1);
    total += nCols;
  }
  return total;
}

/** A ring-grid pitch to start from, coarse to fine. */
export type RinggridPreset = "coarse" | "standard" | "dense" | "fine";

/** The presets' pitches, metres. */
export const RINGGRID_PRESET_PITCH_M: Record<RinggridPreset, number> = {
  coarse: 0.008,
  standard: 0.0068,
  dense: 0.006,
  fine: 0.004,
};

/**
 * A coded hex ring grid of `preset`'s pitch that fills the display of `housing` (the largest
 * reader's for a plate), 4 mm inside its edges, with ringgrid's usual proportions (radii of 0.6
 * and 0.4 of the pitch).
 */
export function recommendedRinggridForDevice(
  housing: TargetHousing | null | undefined,
  preset: RinggridPreset,
): RinggridBoardPreset {
  const dev = deviceSpec(housing === "plate" || !housing ? "pocketbook_inkpad_lite" : housing);
  const wM = (dev.activeWidthMm - 8) / 1000;
  const hM = (dev.activeHeightMm - 8) / 1000;
  const pitch = RINGGRID_PRESET_PITCH_M[preset];
  const stepX = pitch * Math.sqrt(3);
  const stepY = pitch * 1.5;
  const outer = pitch * 0.6;
  const inner = pitch * 0.4;
  const width = pitch * 0.144;
  const cols = Math.max(4, Math.floor((wM - 2 * outer - pitch) / stepX) + 1);
  const rows = Math.max(4, Math.floor((hM - 2 * outer - pitch) / stepY) + 1);
  return {
    kind: "ringgrid",
    pitch_m: Number(pitch.toFixed(6)),
    rows,
    long_row_cols: cols,
    marker_outer_radius_m: Number(outer.toFixed(6)),
    marker_inner_radius_m: Number(inner.toFixed(6)),
    marker_ring_width_m: Number(width.toFixed(6)),
    lattice: "hex",
    coding: "coded",
  };
}
