/**
 * Edits of an enclosure's and a part's surface in a scene document (pure functions on `SceneSpec`,
 * like `edit.ts`'s). The schema keeps an enclosure's reflectances in `[0, 1)`.
 */

import type { EnclosureSpec, PartSpec, SceneSpec } from "@etendue/wasm";

import type { FaceName } from "./enclosure";

/** Reflectance of a matte surface is below 1 (`check_reflectance`: `[0, 1)`). */
export const MAX_REFLECTANCE = 0.99;

/** What a face is: the enclosure's own reflectance, a matte one of its own, or no surface. */
export type FaceMode = "inherit" | "matte" | "open";

/** A face of an enclosure as it is edited. */
export type FaceSpec = NonNullable<NonNullable<EnclosureSpec["faces"]>[FaceName]>;

const clamp = (v: number) => Math.min(MAX_REFLECTANCE, Math.max(0, v));

/** The mode of face `name`. */
export function faceMode(e: EnclosureSpec, name: FaceName): FaceMode {
  const face = e.faces?.[name];
  return face ? (face.type === "open" ? "open" : "matte") : "inherit";
}

function mapEnclosure(scene: SceneSpec, id: string, change: (e: EnclosureSpec) => EnclosureSpec): SceneSpec {
  return { ...scene, enclosures: (scene.enclosures ?? []).map((e) => (e.id === id ? change(e) : e)) };
}

/** Enclosure `id` with its overall reflectance changed (clamped to `[0, 0.99]`). */
export function setEnclosureReflectance(scene: SceneSpec, id: string, value: number): SceneSpec {
  return mapEnclosure(scene, id, (e) => ({ ...e, reflectance: clamp(value) }));
}

/**
 * Face `name` of enclosure `id` set to `mode`; a matte face starts at `reflectance` (the
 * enclosure's, by default). The `faces` object disappears when no face differs.
 */
export function setFaceMode(
  scene: SceneSpec,
  id: string,
  name: FaceName,
  mode: FaceMode,
  reflectance?: number,
): SceneSpec {
  return mapEnclosure(scene, id, (e) => {
    const { [name]: _old, ...rest } = e.faces ?? {};
    const face: FaceSpec | null =
      mode === "open"
        ? { type: "open" }
        : mode === "matte"
          ? { type: "matte", reflectance: clamp(reflectance ?? e.reflectance) }
          : null;
    const faces = face ? { ...rest, [name]: face } : rest;
    const { faces: _faces, ...without } = e;
    return Object.keys(faces).length > 0 ? { ...without, faces } : without;
  });
}

/** Matte face `name` of enclosure `id` with its own reflectance. */
export function setFaceReflectance(scene: SceneSpec, id: string, name: FaceName, value: number): SceneSpec {
  return setFaceMode(scene, id, name, "matte", value);
}

/** Part `id` with its reflectance set; `null` clears it (the renderer's default grey). */
export function setPartReflectance(scene: SceneSpec, id: string, value: number | null): SceneSpec {
  return {
    ...scene,
    parts: (scene.parts ?? []).map((p): PartSpec => {
      if (p.id !== id) return p;
      const { reflectance: _old, ...rest } = p;
      return value === null ? rest : { ...rest, reflectance: clamp(value) };
    }),
  };
}
