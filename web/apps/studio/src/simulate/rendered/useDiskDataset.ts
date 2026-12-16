/**
 * A project cell's dataset on disk (ADR 0009 `datasets/<cell>`), opened when the cell is: what
 * `etendue gt | render | detect` or an earlier session left there becomes the studio's dataset,
 * so the camera wall shows its Blender frames and the Calibrate panel can calibrate it. An edit
 * of the cell drops it (the studio's rule for any dataset); `open` brings it back on request.
 */

import { useCallback, useEffect, useRef, useState } from "react";

import { isTauri } from "../../io/tauri";
import type { Dataset } from "../../kernel/native";
import { pathExists } from "../../kernel/native";
import { datasetFromIndex, datasetIndex } from "../../kernel/renderedDataset";
import type { Studio } from "../../state/studio";

/** Whether `folder` holds a dataset (its ground truth). */
async function hasDataset(folder: string): Promise<boolean> {
  return pathExists(`${folder}/gt.json`).catch(() => false);
}

/**
 * Open the dataset in `folder` once per cell (`cell`), when the studio has none; `open` opens
 * it again, `null` when there is none to open.
 */
export function useDiskDataset({
  active,
  studio,
  cell,
  folder,
  dataset,
  running,
}: {
  active: boolean;
  studio: Studio;
  cell: string;
  folder: string | null;
  dataset: Dataset | null;
  running: boolean;
}): { open: (() => void) | null; failure: string | null } {
  const tried = useRef<string | null>(null);
  const [found, setFound] = useState<string | null>(null);
  const [failure, setFailure] = useState<string | null>(null);

  const load = useCallback(
    (dir: string) => {
      const generation = studio.generation();
      setFailure(null);
      void datasetIndex(dir)
        .then((index) => {
          studio.setDatasetFor(generation, datasetFromIndex(index, `disk-${Date.now()}`));
        })
        .catch((e: unknown) => setFailure(e instanceof Error ? e.message : String(e)));
    },
    [studio],
  );

  useEffect(() => {
    if (!active || !folder || !isTauri()) return;
    let alive = true;
    void hasDataset(folder).then((yes) => {
      if (!alive) return;
      setFound(yes ? folder : null);
      const key = `${cell}|${folder}`;
      if (yes && dataset === null && !running && tried.current !== key) {
        tried.current = key;
        load(folder);
      }
    });
    return () => {
      alive = false;
    };
  }, [active, folder, cell, dataset, running, load]);

  const open = found !== null && found === folder && dataset === null && !running ? () => load(found) : null;
  return { open, failure };
}
