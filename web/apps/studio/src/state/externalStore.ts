/**
 * A small external store for state that two panes share (the camera wall and the controls panel
 * sit in different panes of the shell), read through `useSyncExternalStore`, as `lighting/store.ts`
 * and `glare/store.ts` are. `save` remembers what is a preference; the rest lives for the session.
 */

import { useSyncExternalStore } from "react";

export interface Store<T> {
  get: () => T;
  set: (patch: Partial<T>) => void;
  subscribe: (listener: () => void) => () => void;
}

export function createStore<T extends object>(initial: T, save?: (state: T) => void): Store<T> {
  let state = initial;
  const listeners = new Set<() => void>();
  return {
    get: () => state,
    set: (patch) => {
      const next = { ...state, ...patch };
      if ((Object.keys(patch) as (keyof T)[]).every((k) => Object.is(next[k], state[k]))) return;
      state = next;
      try {
        save?.(state);
      } catch {
        // Remembering a preference is a convenience.
      }
      listeners.forEach((l) => l());
    },
    subscribe: (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
  };
}

/** The store's state, re-rendering on change. */
export function useStore<T>(store: Store<T>): T {
  return useSyncExternalStore(store.subscribe, store.get, store.get);
}

/** The JSON stored under `key`, or `null` (none, unreadable, or no storage). */
export function stored(key: string): unknown {
  try {
    const raw = localStorage.getItem(key);
    return raw ? (JSON.parse(raw) as unknown) : null;
  } catch {
    return null;
  }
}
