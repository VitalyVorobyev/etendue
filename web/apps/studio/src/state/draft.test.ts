import { beforeEach, describe, expect, it, vi } from "vitest";

import type { Project } from "../io/project";
import { Draft, projectKey, sameShape } from "./draft";

const project = (location: string, name: string) => ({ location, manifest: { name } }) as unknown as Project;

describe("sameShape", () => {
  const start = { name: "a", tilt: [0, 0], lens: { f: 1, ep: null }, noise: { read: 1 } };
  it("accepts the same keys, nullable parts and values that changed", () => {
    expect(sameShape({ name: "b", tilt: [1, 2], lens: { f: 2, ep: 3 }, noise: null }, start, 2)).toBe(true);
  });
  it("refuses missing or extra keys, other arrays and other kinds", () => {
    expect(sameShape({ name: "b" }, start, 2)).toBe(false);
    expect(sameShape({ ...start, extra: 1 }, start, 2)).toBe(false);
    expect(sameShape({ ...start, tilt: [1] }, start, 2)).toBe(false);
    expect(sameShape({ ...start, lens: 3 }, start, 2)).toBe(false);
    expect(sameShape({ ...start, lens: { f: 1 } }, start, 2)).toBe(false);
  });
  it("does not look below its depth", () => {
    expect(sameShape({ ...start, lens: { other: 1 } }, start, 1)).toBe(true);
  });
});

describe("Draft", () => {
  beforeEach(() => {
    localStorage.clear();
    vi.useFakeTimers();
  });

  it("keeps a draft per project, written once it settles", () => {
    const a = project("/a", "A");
    const b = project("/b", "B");
    const draft = new Draft<{ v: number }>("test", 1);
    draft.open(a, { v: 0 });
    expect(draft.get()).toBeNull();
    draft.set({ v: 1 });
    draft.set({ v: 2 });
    expect(localStorage.getItem(`etendue-studio:draft:test:${projectKey(a)}`)).toBeNull();
    vi.advanceTimersByTime(300);
    expect(localStorage.getItem(`etendue-studio:draft:test:${projectKey(a)}`)).toBe('{"v":2}');
    // Another project has none; back again, the first one's returns.
    draft.open(b, { v: 0 });
    expect(draft.get()).toBeNull();
    const again = new Draft<{ v: number }>("test", 1);
    again.open(a, { v: 0 });
    expect(again.get()).toEqual({ v: 2 });
    // Back to the starting design forgets it.
    again.set(null);
    again.flush();
    expect(localStorage.getItem(`etendue-studio:draft:test:${projectKey(a)}`)).toBeNull();
  });

  it("drops a stored draft of another shape", () => {
    const a = project("/a", "A");
    localStorage.setItem(`etendue-studio:draft:test:${projectKey(a)}`, '{"w":1}');
    const draft = new Draft<{ v: number }>("test", 1);
    draft.open(a, { v: 0 });
    expect(draft.get()).toBeNull();
  });
});
