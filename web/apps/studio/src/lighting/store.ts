/**
 * How the studio exposes what it draws. There is one view style: the cell lit by its own lights
 * (`scene.lights`, at their power, and an enclosure's walls once solved), with one exposure for
 * the 3-D view and every camera preview — metered (auto) or locked.
 *
 * And which frame the cameras show when the cell has lasers: a target frame (no stripes) or a
 * laser frame. The lasers fire one at a time, each with its camera: in a laser frame a camera's
 * image holds only its own laser's stripe, unless `others` asks to see the rest (a diagnostic:
 * no camera records them). The laser frame is the cameras' (their previews); the 3-D view keeps
 * the target frame's exposure and the station at full power, and draws every stripe.
 */

import { useSyncExternalStore } from "react";

import { exposureFor } from "./exposure";
import { LASER_FRAME_STATION, STRIPE_KEY } from "./stripeMeter";

export type FrameKind = "target" | "laser";

export interface LightingState {
  /** Metered exposure (true) or locked at `ev`. */
  auto: boolean;
  /** The locked exposure, as log₂ of the multiplier. */
  ev: number;
  /** The metered white radiance of the cell (its walls' light included when solved), or `null` when no light reaches a target. */
  metered: number | null;
  /**
   * The walls' irradiance on the brightest target, W/m² (the median over the captures), when the
   * meter counts an enclosure's walls; `null` otherwise.
   */
  walls: number | null;
  /**
   * The radiance of the brightest large matte surface the 3-D view shows (`viewExposure.ts`),
   * W/(m²·sr), or `null` when none is lit. The view's exposure only.
   */
  brightest: number | null;
  /** The metered stripe radiance of its lasers (`stripeMeter.ts`), or `null` when no stripe lands. */
  stripe: number | null;
  frame: FrameKind;
  /** Draw the other lasers' stripes in each camera's laser frame too (not captured; off by default). */
  others: boolean;
}

const KEY = "etendue-studio:lighting";
export const EV_RANGE: readonly [number, number] = [-8, 8];

const DEFAULTS: LightingState = {
  auto: true,
  ev: 0,
  metered: null,
  walls: null,
  brightest: null,
  stripe: null,
  frame: "laser",
  others: false,
};

function load(): LightingState {
  try {
    const raw = localStorage.getItem(KEY);
    if (!raw) return DEFAULTS;
    // A `mode` kept from before the one view style is ignored (and dropped at the next save).
    const v = JSON.parse(raw) as Partial<LightingState>;
    return {
      ...DEFAULTS,
      auto: v.auto !== false,
      ev: typeof v.ev === "number" && Number.isFinite(v.ev) ? clampEv(v.ev) : 0,
      frame: v.frame === "target" ? "target" : "laser",
    };
  } catch {
    return DEFAULTS;
  }
}

export function clampEv(ev: number): number {
  return Math.min(EV_RANGE[1], Math.max(EV_RANGE[0], ev));
}

/** The target frame's exposure multiplier: metered (auto) or locked. The 3-D view's exposure. */
export function targetExposure(state: LightingState): number {
  if (!state.auto) return 2 ** state.ev;
  return state.metered !== null && state.metered > 0 ? exposureFor(state.metered) : 1;
}

/** Whether the cameras draw a laser frame with its own exposure: a laser frame with a metered stripe. */
export function laserExposed(state: LightingState): boolean {
  return state.frame === "laser" && state.stripe !== null && state.stripe > 0;
}

/**
 * The exposure multiplier the camera previews draw with. A laser frame is exposed for its stripes
 * (`STRIPE_KEY`); a locked exposure keeps the two frames' metered ratio.
 */
export function exposureOf(state: LightingState): number {
  const target = targetExposure(state);
  if (!laserExposed(state)) return target;
  const laser = STRIPE_KEY / state.stripe!;
  if (state.auto) return laser;
  const metered = state.metered !== null && state.metered > 0 ? exposureFor(state.metered) : 1;
  return target * (laser / metered);
}

/**
 * How much the station light is scaled in the camera previews (`previewScale.ts`). In a laser frame, exposed for its
 * stripes, the station shows at {@link LASER_FRAME_STATION} of its target-frame level: its light
 * is scaled so that, at the laser frame's exposure, the white is drawn that much below where the
 * target frame draws it.
 */
export function stationScale(state: LightingState): number {
  if (!laserExposed(state)) return 1;
  return (LASER_FRAME_STATION * targetExposure(state)) / exposureOf(state);
}

type Listener = () => void;

/** A store of {@link LightingState}; `lighting` is the studio's one. */
export class LightingStore {
  #state: LightingState;
  readonly #listeners = new Set<Listener>();

  constructor(initial: LightingState = load()) {
    this.#state = initial;
  }

  get = (): LightingState => this.#state;

  subscribe = (l: Listener): (() => void) => {
    this.#listeners.add(l);
    return () => this.#listeners.delete(l);
  };

  set = (patch: Partial<LightingState>): void => {
    const next = { ...this.#state, ...patch };
    if (patch.ev !== undefined) next.ev = clampEv(patch.ev);
    if (
      next.auto === this.#state.auto &&
      next.ev === this.#state.ev &&
      next.metered === this.#state.metered &&
      next.brightest === this.#state.brightest &&
      next.stripe === this.#state.stripe &&
      next.frame === this.#state.frame &&
      next.others === this.#state.others
    ) {
      return;
    }
    // Locking keeps the picture: the locked exposure starts at the metered one.
    if (patch.auto === false && this.#state.auto && patch.ev === undefined) {
      next.ev = clampEv(Math.log2(targetExposure(this.#state)));
    }
    this.#state = next;
    try {
      const { auto, ev, frame } = next;
      localStorage.setItem(KEY, JSON.stringify({ auto, ev, frame }));
    } catch {
      // Remembering the lighting is a convenience.
    }
    this.#listeners.forEach((l) => l());
  };
}

export const lighting = new LightingStore();

/** The studio's lighting state, re-rendering on change. */
export function useLighting(store: LightingStore = lighting): LightingState {
  return useSyncExternalStore(store.subscribe, store.get, store.get);
}
