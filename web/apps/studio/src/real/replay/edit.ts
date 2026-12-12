/**
 * The cell panel's edits (P24e): each returns a new document, changing only what it names, so an
 * edit never rewrites a field the user did not touch.
 */

import type { LibraryItem } from "@etendue/wasm";

import { DEFAULT_FILL, type PhotometricCell, type SensorPart, type SurfaceSpec } from "./cell";

type Table = PhotometricCell["table"];
type Optics = PhotometricCell["optics"];
type Render = NonNullable<PhotometricCell["render"]>;
type Exposure = PhotometricCell["exposure"];

/** The automatic exposure a cell switched to automatic takes: the example cell's. */
export const AUTO_EXPOSURE: Exposure = { type: "auto", fill: DEFAULT_FILL, min_s: 0.00001, max_s: 0.1 };
/** The fixed exposure a cell switched to fixed takes: 10 ms. */
export const FIXED_EXPOSURE: Exposure = { type: "fixed", exposure_s: 0.01 };

export function setTable(cell: PhotometricCell, patch: Partial<Table>): PhotometricCell {
  return { ...cell, table: { ...cell.table, ...patch } };
}

export function setOptics(cell: PhotometricCell, patch: Partial<Optics>): PhotometricCell {
  return { ...cell, optics: { ...cell.optics, ...patch } };
}

/** `optics` without the optional `key` (back to the document's default). */
export function clearOptics(cell: PhotometricCell, key: "focus_distance_m" | "pixel_pitch_m"): PhotometricCell {
  const { [key]: _, ...optics } = cell.optics;
  return { ...cell, optics };
}

export function setRender(cell: PhotometricCell, patch: Partial<Render>): PhotometricCell {
  return { ...cell, render: { ...cell.render, ...patch } };
}

export function setExposure(cell: PhotometricCell, exposure: Exposure): PhotometricCell {
  return { ...cell, exposure };
}

/** The exposure switched to `type`: the one it had if it is that type, else the default of that type. */
export function exposureOf(cell: PhotometricCell, type: Exposure["type"]): PhotometricCell {
  if (cell.exposure.type === type) return cell;
  return setExposure(cell, type === "auto" ? AUTO_EXPOSURE : FIXED_EXPOSURE);
}

/** The surface given inline. */
export function setSurface(cell: PhotometricCell, surface: SurfaceSpec): PhotometricCell {
  return { ...cell, surface };
}

/** The sensor given inline. */
export function setSensor(cell: PhotometricCell, sensor: SensorPart): PhotometricCell {
  return { ...cell, sensor };
}

/** A library sensor's part, as a cell holds it inline. */
export function sensorOfItem(item: LibraryItem): SensorPart | null {
  return item.sensor ? { ...item.sensor } : null;
}

/** A library target's surface, as a cell holds it inline; `null` for a target without one. */
export function surfaceOfItem(item: LibraryItem): SurfaceSpec | null {
  return item.target?.surface ? { ...item.target.surface } : null;
}
