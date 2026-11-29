import type { Playhead } from "@vitavision/workbench";
import { useEffect, useLayoutEffect, useRef, useState } from "react";

/**
 * The playhead's index, re-rendering at most every `ms` milliseconds — for views too heavy to
 * redraw on every animation frame (charts). The last change always lands.
 */
export function useThrottledPlayhead(playhead: Playhead, ms: number): number {
  const [k, setK] = useState(playhead.get);
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | undefined;
    let last = 0;
    const flush = () => {
      timer = undefined;
      last = performance.now();
      setK(playhead.get());
    };
    const unsubscribe = playhead.subscribe(() => {
      if (timer !== undefined) return;
      timer = setTimeout(flush, Math.max(0, ms - (performance.now() - last)));
    });
    return () => {
      unsubscribe();
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [playhead, ms]);
  return k;
}

/**
 * `select(k)` at the playhead's index `k`, re-rendering the caller only when it changes (checked
 * at most every `ms` milliseconds), and not subscribed at all while `select` is `null` (then
 * `null`). For hooks that run in the App, where following the raw index would re-render the whole
 * studio at the playhead's rate (P23): the Motion workspace's step at the playhead, say.
 * `select` should return a primitive.
 */
export function usePlayheadSelect<T>(playhead: Playhead, ms: number, select: ((k: number) => T) | null): T | null {
  const latest = useRef(select);
  useLayoutEffect(() => {
    latest.current = select;
  });
  const [, setSeen] = useState<T | null>(null);
  const enabled = select !== null;
  useEffect(() => {
    if (!enabled) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let last = 0;
    const flush = () => {
      timer = undefined;
      last = performance.now();
      const f = latest.current;
      if (f) setSeen(f(playhead.get()));
    };
    flush();
    const unsubscribe = playhead.subscribe(() => {
      if (timer !== undefined) return;
      timer = setTimeout(flush, Math.max(0, ms - (performance.now() - last)));
    });
    return () => {
      unsubscribe();
      if (timer !== undefined) clearTimeout(timer);
    };
  }, [playhead, ms, enabled]);
  return select ? select(playhead.get()) : null;
}
