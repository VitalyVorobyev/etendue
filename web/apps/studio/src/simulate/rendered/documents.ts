/**
 * A cell's photometric document (the camera equation's sensor, exposure and blur, which
 * `etendue station import` writes): which one "Render this pose" and Generate render with. A
 * `photometric.json` in the cell's folder is the cell's own and wins; else the project's
 * `photometric*.json` naming the cell's cameras (`documentFor`); a document chosen by name wins
 * over both. `etendue project check` checks a cell's own document against its cameras.
 */

import { useEffect, useState } from "react";

import type { OpticsSpec } from "@etendue/wasm";

import type { FileSource } from "../../io/source";
import { createStore, useStore } from "../../state/externalStore";

/** Bumped when the project's documents change on disk (a station imported): they are read again. */
const written = createStore({ version: 0 });

/** Say that the project's photometric documents changed on disk. */
export function documentsChanged(): void {
  written.set({ version: written.get().version + 1 });
}

/** A cell's own photometric document, in its folder (`etendue_cli::project::CELL_PHOTOMETRIC`). */
export const CELL_DOCUMENT = "photometric.json";

/** What the studio shows of a photometric document, as it reads (the values are the document's). */
export interface PhotometricDoc {
  /** The name it is chosen by (its path in the project) and its absolute path. */
  name: string;
  path: string;
  /** A fixed exposure, seconds; null for an automatic one. */
  exposureS: number | null;
  /** The conversion gain, DN per electron (null: the full well reaches the top code). */
  gainDnPerElectron: number | null;
  bits: number | null;
  /** The laser frame's own exposure and gain, if the document gives one. */
  laserFrame: { exposureS: number; gain: number } | null;
  /** The cameras the document names (its blur and optics). */
  cameras: string[];
  /** The wavelength the document lights at, nm (null when it gives none). */
  wavelengthNm: number | null;
  /** The document's `blur` map, by camera id, as it reads (`simulate/blur/model.ts` edits it). */
  blur: Record<string, BlurEntry>;
  /** The document's `optics` map, by camera id: the optics of cameras whose scene gives none. */
  optics: Record<string, OpticsSpec>;
}

/** A camera's entry of a photometric document's `blur` map. */
export interface BlurEntry {
  optics?: OpticsSpec | null;
  floor_sigma_px?: number;
  margin_px?: number;
}

interface RawDoc {
  exposure?: { type?: string; exposure_s?: number };
  gain_dn_per_electron?: number;
  bits?: number;
  laser_frame?: { exposure_s?: number; gain?: number };
  wavelength_nm?: number;
  blur?: Record<string, BlurEntry>;
  optics?: Record<string, OpticsSpec>;
}

/** `text` as a photometric document's studio view, or null when it is not one. */
export function photometricDoc(name: string, path: string, text: string): PhotometricDoc | null {
  let raw: RawDoc;
  try {
    raw = JSON.parse(text) as RawDoc;
  } catch {
    return null;
  }
  if (typeof raw !== "object" || raw === null || typeof raw.exposure !== "object") return null;
  const lf = raw.laser_frame;
  return {
    name,
    path,
    exposureS:
      raw.exposure.type === "fixed" && typeof raw.exposure.exposure_s === "number" ? raw.exposure.exposure_s : null,
    gainDnPerElectron: typeof raw.gain_dn_per_electron === "number" ? raw.gain_dn_per_electron : null,
    bits: typeof raw.bits === "number" ? raw.bits : null,
    laserFrame: lf && typeof lf.exposure_s === "number" ? { exposureS: lf.exposure_s, gain: lf.gain ?? 1 } : null,
    cameras: [...new Set([...Object.keys(raw.blur ?? {}), ...Object.keys(raw.optics ?? {})])].sort(),
    wavelengthNm: typeof raw.wavelength_nm === "number" ? raw.wavelength_nm : null,
    blur: raw.blur ?? {},
    optics: raw.optics ?? {},
  };
}

/** `name` in `folder` of a source (`""` is its root). */
function inFolder(folder: string, name: string): string {
  return folder === "" ? name : `${folder.replace(/\/+$/, "")}/${name}`;
}

/** The document at `path` of `source`, named `name`; null when it is not there or not one. */
async function readDoc(source: FileSource, path: string, name: string): Promise<PhotometricDoc | null> {
  const text = await source.readText(path).catch(() => null);
  return text === null ? null : photometricDoc(name, source.absolute?.(path) ?? path, text);
}

/** The photometric documents (`photometric*.json`) in `folder` of `source`, by name. */
export async function photometricDocs(source: FileSource, folder: string): Promise<PhotometricDoc[]> {
  const names = ((await source.list?.(folder)) ?? []).filter((n) => /^photometric.*\.json$/.test(n)).sort();
  const docs = await Promise.all(names.map((name) => readDoc(source, inFolder(folder, name), name)));
  return docs.filter((d): d is PhotometricDoc => d !== null);
}

/**
 * The project's document for a cell of `cameras`: the one naming exactly these cameras, else one
 * naming them all, else one naming none (`photometric.json`, say); null when none fits.
 */
export function documentFor(docs: readonly PhotometricDoc[], cameras: readonly string[]): PhotometricDoc | null {
  const all = (d: PhotometricDoc) => cameras.every((c) => d.cameras.includes(c));
  return (
    docs.find((d) => all(d) && d.cameras.length === cameras.length) ??
    docs.find(all) ??
    docs.find((d) => d.cameras.length === 0) ??
    null
  );
}

/** The documents a cell can render with: its own, and the project's. */
export interface CellDocs {
  cell: PhotometricDoc | null;
  project: PhotometricDoc[];
}

/** Every document of `docs`, the cell's own first. */
export function allDocs(docs: CellDocs): PhotometricDoc[] {
  return docs.cell ? [docs.cell, ...docs.project] : docs.project;
}

/** Read the documents of the cell in folder `cell` (relative to the project; null: not a cell of it). */
export async function cellDocs(source: FileSource, root: string, cell: string | null): Promise<CellDocs> {
  const [own, project] = await Promise.all([
    cell === null ? null : readDoc(source, inFolder(inFolder(root, cell), CELL_DOCUMENT), `${cell}/${CELL_DOCUMENT}`),
    photometricDocs(source, root).catch(() => []),
  ]);
  return { cell: own, project };
}

/** Why a document is the one in use. */
export type DocWhy = "chosen" | "cell" | "cameras";

/** The document a cell renders with and why, or null when none applies. */
export interface DocChoice {
  doc: PhotometricDoc;
  why: DocWhy;
}

/** The document for a cell of `cameras`: the one `chosen` by name, else the cell's own, else the project's. */
export function resolveDocument(docs: CellDocs, cameras: readonly string[], chosen: string | null): DocChoice | null {
  const picked = chosen === null ? undefined : allDocs(docs).find((d) => d.name === chosen);
  if (picked) return { doc: picked, why: "chosen" };
  if (docs.cell) return { doc: docs.cell, why: "cell" };
  const fits = documentFor(docs.project, cameras);
  return fits ? { doc: fits, why: "cameras" } : null;
}

/** What the studio says of why a document is in use. */
export const DOC_WHY: Record<DocWhy, string> = {
  chosen: "chosen here",
  cell: "the cell's own",
  cameras: "the project's, for these cameras",
};

/** A Select's options for `docs`, the cell's own labelled as such. */
export function docOptions(docs: CellDocs): { value: string; label: string }[] {
  return allDocs(docs).map((d) => ({
    value: d.name,
    label: d === docs.cell ? `${CELL_DOCUMENT} (the cell's)` : d.name,
  }));
}

/** Where a cell's documents are: the project's source and folder, and the cell's folder in it. */
export interface DocPlace {
  source: FileSource;
  root: string;
  /** The cell's folder, relative to the project; null when the scene is not a cell of it. */
  cell: string | null;
}

/** The documents of the cell at `place`, read once per place and again when they change on disk; null until first read. */
export function useCellDocs(place: DocPlace | null): CellDocs | null {
  const { version } = useStore(written);
  const [found, setFound] = useState<{ place: DocPlace; version: number; docs: CellDocs } | null>(null);
  useEffect(() => {
    if (!place) return;
    let live = true;
    void cellDocs(place.source, place.root, place.cell).then((docs) => {
      if (live) setFound({ place, version, docs });
    });
    return () => {
      live = false;
    };
  }, [place, version]);
  // The documents read before a change stay shown until they are read again.
  return found !== null && found.place === place ? found.docs : null;
}
