/**
 * A scene saved to another folder: the shell rewrites the paths it names relative to itself
 * (robot manifests, part meshes; `src-tauri/src/docs.rs`) and returns the scene as written. The
 * studio then takes those paths, by entity id, into the scene it holds and its history, and
 * resolves the scene's files (a part's mesh) from the new folder.
 */

import type { SceneSpec } from "@etendue/wasm";

import { join } from "./paths";
import { fileUrl, parentDir, splitAbsolute } from "./tauri";

/** `scene` with the robot manifests and part meshes of `written` (the same scene, written elsewhere), by id. */
export function rebasePaths(scene: SceneSpec, written: SceneSpec): SceneSpec {
  const manifests = new Map((written.robots ?? []).map((r) => [r.id, r.manifest]));
  const meshes = new Map((written.parts ?? []).map((p) => [p.id, p.mesh]));
  const robots = scene.robots?.some((r) => (manifests.get(r.id) ?? r.manifest) !== r.manifest)
    ? scene.robots.map((r) => ({ ...r, manifest: manifests.get(r.id) ?? r.manifest }))
    : null;
  const parts = scene.parts?.some((p) => (meshes.get(p.id) ?? p.mesh) !== p.mesh)
    ? scene.parts.map((p) => ({ ...p, mesh: meshes.get(p.id) ?? p.mesh }))
    : null;
  if (!robots && !parts) return scene;
  return { ...scene, ...(robots ? { robots } : {}), ...(parts ? { parts } : {}) };
}

/** Whether `path` is absolute (POSIX, or a Windows drive). */
function isAbsolute(path: string): boolean {
  return /^(\/|[A-Za-z]:[\\/])/.test(path);
}

/** The URL of a file named relative to the scene file at absolute path `scene` (Tauri shell). */
export function sceneAssetUrl(scene: string): (path: string) => string {
  const { root, relative } = splitAbsolute(parentDir(scene));
  return (path) => (isAbsolute(path) ? fileUrl(path) : fileUrl(`${root}${join(relative, path)}`));
}
