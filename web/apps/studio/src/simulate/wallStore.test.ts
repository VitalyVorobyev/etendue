import { describe, expect, it } from "vitest";

import { createStore } from "../state/externalStore";
import { parseFolds } from "./panel/folds";
import { WALL_PREFS, parseWallPrefs } from "./wallStore";

describe("the wall's and the panel's remembered state", () => {
  it("the wall's preferences: what was stored, the defaults for anything else", () => {
    expect(parseWallPrefs(null)).toEqual(WALL_PREFS);
    expect(parseWallPrefs("not an object")).toEqual(WALL_PREFS);
    expect(parseWallPrefs({ truth: true, scale: 200, detected: "no" })).toEqual({
      ...WALL_PREFS,
      truth: true,
      scale: 200,
    });
    expect(parseWallPrefs({ scale: -1 }).scale).toBe(WALL_PREFS.scale);
  });

  it("the folds: only the reader's choices, of folds that exist", () => {
    expect(parseFolds(null)).toEqual({});
    expect(parseFolds([true])).toEqual({});
    expect(parseFolds({ view: false, dataset: true, results: "open", gone: true })).toEqual({
      view: false,
      dataset: true,
    });
  });

  it("a store tells its readers of a change, and of nothing else", () => {
    const store = createStore({ a: 1, b: "x" });
    let calls = 0;
    const stop = store.subscribe(() => calls++);
    store.set({ a: 1 });
    expect(calls).toBe(0);
    store.set({ a: 2 });
    expect(store.get()).toEqual({ a: 2, b: "x" });
    expect(calls).toBe(1);
    stop();
    store.set({ b: "y" });
    expect(calls).toBe(1);
  });
});
