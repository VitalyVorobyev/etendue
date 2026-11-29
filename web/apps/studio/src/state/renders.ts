/**
 * Render counts for the render-count gate (P23, `e2e/renders.spec.ts`): a component that calls
 * `countRender(name)` adds one to `window.__etendueRenders[name]` per render, when a test has
 * set that object before the app loads. Otherwise it does nothing (one property read).
 */
export function countRender(name: string): void {
  const counts = (globalThis as { __etendueRenders?: Record<string, number> }).__etendueRenders;
  if (counts) counts[name] = (counts[name] ?? 0) + 1;
}
