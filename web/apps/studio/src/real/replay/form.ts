/**
 * What the replay panel edits (P24e), kept by the workspace so a workspace switch does not reset
 * it, and the cell's library files read for display.
 */

import { useEffect, useState } from "react";

import type { Project } from "../../io/project";
import { parentDir } from "../../io/tauri";
import type { CoverModel } from "../../kernel/replay";
import {
  DEFAULT_CELL,
  type PhotometricCell,
  type SensorPart,
  type SurfaceSpec,
  absoluteFile,
  librarySensor,
  librarySurface,
} from "./cell";

/** The replay's choices: the cell and where it was read from, the replay's name and options. */
export interface ReplayForm {
  cell: PhotometricCell;
  /**
   * The file the cell was read from or saved to (its library files are relative to it); `null`
   * for a cell made in the studio, whose library files are the data root's `examples/` ones.
   */
  origin: string | null;
  name: string;
  cpu: boolean;
  /** The cover the calibration models; `null`: the CLI's default for the cell. */
  coverModel: CoverModel | null;
}

export const REPLAY_FORM: ReplayForm = {
  cell: DEFAULT_CELL,
  origin: null,
  name: "table",
  cpu: false,
  coverModel: null,
};

/** The folder a cell's relative library files are taken from. */
export function cellFolder(origin: string | null, examples: string | null): string | null {
  return origin !== null ? parentDir(origin) : examples;
}

/** A cell's library files as read: `undefined` while reading, `null` when they do not read here. */
export interface Resolved {
  surface: SurfaceSpec | null | undefined;
  sensor: SensorPart | null | undefined;
}

/**
 * The surface and sensor `cell` gives, inline or as a library file: from `project`'s library, or
 * read through `read` from `folder` (the desktop app).
 */
export function useResolved(
  cell: PhotometricCell,
  project: Project | null,
  folder: string | null,
  read: ((path: string) => Promise<string>) | null,
): Resolved {
  const surface = useFile(cell.surface, folder, read, (file) => librarySurface(file, project), "surface");
  const sensor = useFile(cell.sensor, folder, read, (file) => librarySensor(file, project), "sensor");
  return { surface, sensor };
}

function useFile<T extends object>(
  value: string | T,
  folder: string | null,
  read: ((path: string) => Promise<string>) | null,
  library: (file: string) => T | null,
  kind: "surface" | "sensor",
): T | null | undefined {
  const file = typeof value === "string" ? value : null;
  const known = file === null ? (value as T) : library(file);
  const path = file !== null && known === null && folder !== null && read !== null ? absoluteFile(file, folder) : null;
  const [read_, setRead] = useState<{ path: string; value: T | null } | null>(null);
  useEffect(() => {
    if (path === null || read === null) return;
    let live = true;
    void read(path)
      .then((text) => {
        const item = JSON.parse(text) as { sensor?: T; target?: { surface?: T } };
        return (kind === "sensor" ? item.sensor : item.target?.surface) ?? null;
      })
      .catch(() => null)
      .then((v) => live && setRead({ path, value: v }));
    return () => {
      live = false;
    };
  }, [path, read, kind]);
  if (known !== null) return known;
  if (path === null) return null;
  return read_?.path === path ? read_.value : undefined;
}
