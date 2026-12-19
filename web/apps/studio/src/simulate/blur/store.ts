/**
 * What the blur fold was set to for the open cell and photometric document: the blur part of the
 * document as edited, and the camera shown. Held outside the fold so that folding it away loses
 * nothing; a cell or a document opened anew starts from the document's own values. Not remembered
 * across reloads, and not written to the document: the render takes the document as it is on disk.
 */

import type { PhotometricRequest } from "../../kernel/native";
import { createStore, useStore } from "../../state/externalStore";
import type { BlurDoc } from "./model";

interface BlurSettings {
  /** The cell and document the edits are of (`cell|document`). */
  key: string | null;
  /** The document as edited; null: as it reads. */
  edited: BlurDoc | null;
  camera: string | null;
}

const FRESH: BlurSettings = { key: null, edited: null, camera: null };

const store = createStore<BlurSettings>(FRESH);

/** The edited blur document of `key` (null: none yet), the camera chosen, and their setters. */
export function useBlurSettings(key: string): {
  edited: BlurDoc | null;
  camera: string | null;
  edit: (change: (base: BlurDoc) => BlurDoc, base: BlurDoc) => void;
  revert: () => void;
  chooseCamera: (id: string) => void;
} {
  const s = useStore(store);
  const mine = s.key === key;
  return {
    edited: mine ? s.edited : null,
    camera: s.camera,
    edit: (change, base) => {
      const now = store.get();
      store.set({ key, edited: change(now.key === key && now.edited ? now.edited : base) });
    },
    revert: () => store.set({ key, edited: null }),
    chooseCamera: (camera) => store.set({ camera }),
  };
}

/** The store's key for a cell and the document its edits are of. */
export const blurKey = (cell: string, document: string): string => `${cell}|${document}`;

/**
 * What a native render of the cell with `document` takes over the document's blur: the blur and
 * optics maps as edited in the fold (blur off is a camera left out), or nothing while unedited.
 */
export function blurRequest(key: string): Pick<PhotometricRequest, "blur" | "optics"> {
  const s = store.get();
  return s.key === key && s.edited ? { blur: s.edited.blur, optics: s.edited.optics } : {};
}
