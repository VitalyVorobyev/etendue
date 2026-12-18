/**
 * The dataset form of the open cell (`DatasetPanel`), held outside the panel so that folding it
 * away, or hiding the panel, loses nothing; a cell opened anew starts from the defaults again.
 * Not remembered across reloads.
 */

import { createStore, useStore } from "../state/externalStore";

/** Everything the form edits, all optional until the user touches it (defaults fill in). */
export interface DatasetForm {
  output?: string;
  sensor?: string | null;
  render: boolean;
  samples: number;
  supersample: number;
  cameras: string[] | null;
  cpu: boolean;
  /** A ring grid's centres from calibration-rs's photometric fit, not from the ellipses. */
  ringgridPhotometric: boolean;
  /**
   * What the images are: a photometric document by name, or `null` for a picture (no photometry);
   * absent, the cell's document (its own, else the project's for its cameras), else a picture.
   */
  photometric?: string | null;
}

const FRESH: DatasetForm = {
  render: true,
  samples: 16,
  supersample: 4,
  cameras: null,
  cpu: false,
  ringgridPhotometric: false,
};

const store = createStore<{ cell: string | null; form: DatasetForm }>({ cell: null, form: FRESH });

/** `cell`'s form and a setter that patches it. */
export function useDatasetForm(cell: string): [DatasetForm, (patch: Partial<DatasetForm>) => void] {
  const s = useStore(store);
  const set = (patch: Partial<DatasetForm>) => {
    const now = store.get();
    store.set({ cell, form: { ...(now.cell === cell ? now.form : FRESH), ...patch } });
  };
  return [s.cell === cell ? s.form : FRESH, set];
}
