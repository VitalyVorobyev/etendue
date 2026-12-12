/**
 * A replay's name (P24e): the folder it is kept in beside its run (`replays/<name>`), checked as
 * the shell checks it (`src-tauri/src/replay.rs`, `name_problem` and `replay_folder`).
 */

/** Windows' reserved device names: no file or folder is named one, with or without an extension. */
const DEVICE = /^(CON|PRN|AUX|NUL|COM[1-9]|LPT[1-9])$/i;

/**
 * Why `name` is not a replay's name, or `null`: up to 64 letters, digits, `-`, `_` and `.`,
 * neither starting nor ending with a dot, and not a Windows device name.
 */
export function nameProblem(name: string): string | null {
  if (!/^[A-Za-z0-9_-]([A-Za-z0-9._-]{0,62}[A-Za-z0-9_-])?$/.test(name)) {
    return "Up to 64 letters, digits, -, _ or ., neither starting nor ending with a dot.";
  }
  const stem = name.split(".")[0] ?? name;
  return DEVICE.test(stem) ? `${stem.toUpperCase()} is a device name on Windows.` : null;
}

/** The kept replay `name` is, in any case (a folder name is one on macOS and Windows), or `null`. */
export function keptName(name: string, kept: readonly string[]): string | null {
  const lower = name.toLowerCase();
  return kept.find((k) => k.toLowerCase() === lower) ?? null;
}
