import { useEffect, useRef } from "react";

import { type PoseRenderProps, usePoseRender } from "./usePoseRender";

/** A change is settled this long after its last step (ms). */
const SETTLE_MS = 250;

/**
 * Shows a change of the light, the exposure or the gain without a render, wherever it was made: as
 * soon as one settles, an attempt is made of the renders kept, which hold each light's part apart.
 * Draws nothing. A change they cannot show (a light moved, an enclosure's light) leaves the image
 * as it is, marked as before the change.
 */
export function InstantLight(props: PoseRenderProps) {
  const { lights, light, attempts, state, ready, k, shownAt, make, setSettings } = usePoseRender(props);
  // A power set on the light itself wins over the one tried in the Render fold before it.
  const cell = props.current.loaded.origin ?? props.current.loaded.label;
  const powers = JSON.stringify(lights.map((l) => [l.id, l.power_w]));
  const seen = useRef({ cell, powers });
  useEffect(() => {
    const before = seen.current;
    seen.current = { cell, powers };
    if (before.cell !== cell || before.powers === powers) return;
    const old = new Map(JSON.parse(before.powers) as [string, number][]);
    const changed = (JSON.parse(powers) as [string, number][]).filter(([id, w]) => old.has(id) && old.get(id) !== w);
    setSettings(({ overrides }) => ({
      overrides: {
        ...overrides,
        lights: Object.fromEntries(
          Object.entries(overrides.lights).filter(([id]) => !changed.some(([other]) => other === id)),
        ),
      },
    }));
  });
  const last = attempts.at(-1)?.light ?? null;
  const tried = useRef<string | null>(null);
  const makeNow = useRef(make);
  useEffect(() => {
    makeNow.current = make;
  });
  const wanted = ready && state.run === null && shownAt === k && last !== null && light !== last;
  useEffect(() => {
    if (!wanted || tried.current === light) return;
    const timer = setTimeout(() => {
      tried.current = light;
      makeNow.current(true);
    }, SETTLE_MS);
    return () => clearTimeout(timer);
  }, [wanted, light]);
  // Back at the light of the last attempt: the same change may be tried again.
  useEffect(() => {
    if (light === last) tried.current = null;
  }, [light, last]);
  return null;
}
