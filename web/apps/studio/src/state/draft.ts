/**
 * A design being edited outside the open cell (the Optics workspace's head, the Rigs workspace's
 * rig): kept per project in local storage, so it survives a reload, and held outside React, so
 * an edit re-renders only the panes that show it (`useDraft`), not the whole studio.
 */

import { useSyncExternalStore } from "react";

import type { Project } from "../io/project";

/** Where `project`'s drafts are stored: its location and name (the built-in examples' too). */
export function projectKey(project: Project | null): string | null {
  return project ? `${project.location}::${project.manifest.name}` : null;
}

/**
 * Whether `stored` has the shape of `start` to `depth` levels: an object with the same keys, an
 * array of the same length, a primitive where `start` has one. `null` matches anything (a part's
 * optional data), and below `depth` anything goes (a rig unit's camera, whose fields vary).
 */
export function sameShape(stored: unknown, start: unknown, depth: number): boolean {
  if (stored === null || start === null) return true;
  const object = (v: unknown) => typeof v === "object";
  if (object(start) !== object(stored)) return false;
  if (!object(start) || depth === 0) return true;
  if (Array.isArray(start) !== Array.isArray(stored)) return false;
  if (Array.isArray(start)) return (stored as unknown[]).length === start.length;
  const s = stored as Record<string, unknown>;
  const t = start as Record<string, unknown>;
  const a = Object.keys(t).sort();
  const b = Object.keys(s).sort();
  return a.length === b.length && a.every((k, i) => k === b[i] && sameShape(s[k], t[k], depth - 1));
}

const WRITE_MS = 250;

/**
 * One kind of draft (`name`), per project: `null` until edited (the workspace then shows its
 * starting design). Stored under `etendue-studio:draft:<name>:<project>`, written at most every
 * 250 ms while it changes and when the page hides.
 */
export class Draft<T> {
  readonly #name: string;
  readonly #depth: number;
  readonly #listeners = new Set<() => void>();
  #key: string | null = null;
  #value: T | null = null;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** Changed since it was last written. */
  #dirty = false;

  /** `depth`: how deep a stored draft must match the starting design's shape (`sameShape`). */
  constructor(name: string, depth: number) {
    this.#name = name;
    this.#depth = depth;
    if (typeof window !== "undefined") window.addEventListener("pagehide", () => this.flush());
  }

  readonly get = (): T | null => this.#value;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #storageKey(key: string): string {
    return `etendue-studio:draft:${this.#name}:${key}`;
  }

  #emit(): void {
    for (const l of this.#listeners) l();
  }

  /**
   * Show `project`'s draft: the stored one if it has the shape of `start` (the design the
   * workspace starts from), else none. Does nothing for the project already shown.
   */
  open(project: Project | null, start: T | null): void {
    const key = projectKey(project);
    if (key === this.#key) return;
    this.flush();
    this.#key = key;
    let value: T | null = null;
    if (key !== null && start !== null) {
      try {
        const text = localStorage.getItem(this.#storageKey(key));
        const stored: unknown = text === null ? null : JSON.parse(text);
        if (stored !== null && sameShape(stored, start, this.#depth)) value = stored as T;
      } catch {
        // Storage may be unavailable, or hold something else: start from the project's design.
      }
    }
    this.#value = value;
    this.#emit();
  }

  /** Replace the draft (`null`: back to the starting design). */
  readonly set = (value: T | null): void => {
    this.#value = value;
    this.#dirty = true;
    this.#emit();
    this.#timer ??= setTimeout(() => this.flush(), WRITE_MS);
  };

  /** Write the draft now, if it changed. */
  flush(): void {
    if (this.#timer !== undefined) clearTimeout(this.#timer);
    this.#timer = undefined;
    if (this.#key === null || !this.#dirty) return;
    this.#dirty = false;
    try {
      const key = this.#storageKey(this.#key);
      if (this.#value === null) localStorage.removeItem(key);
      else localStorage.setItem(key, JSON.stringify(this.#value));
    } catch {
      // Keeping the draft is a convenience.
    }
  }
}

/** The draft's value; re-renders the caller when it changes. */
export function useDraft<T>(draft: Draft<T>): T | null {
  return useSyncExternalStore(draft.subscribe, draft.get, draft.get);
}
