/**
 * The Detector panel's settings of the open cell: what the next detection runs with, or null for
 * etendue's own for the target. Held outside the panel, so that folding it away loses nothing.
 */

import { useEffect, useState } from "react";

import type { SceneSpec } from "@etendue/wasm";

import { type DefaultDetector, type DetectorSection, defaultDetector } from "../../kernel/native";
import { createStore, useStore } from "../../state/externalStore";

const store = createStore<{ cell: string | null; section: DetectorSection | null }>({ cell: null, section: null });

/** `cell`'s settings (null: the default ones) and their setter. */
export function useDetectorSection(cell: string): [DetectorSection | null, (section: DetectorSection | null) => void] {
  const s = useStore(store);
  return [s.cell === cell ? s.section : null, (section) => store.set({ cell, section })];
}

/** What the scene's target is detected with by default: undefined while asked, null for a target nothing detects. */
export function useDefaultDetector(scene: SceneSpec): DefaultDetector | null | undefined {
  // An edit replaces the scene's objects: the geometry's text says whether it is another target.
  const geometry = JSON.stringify(scene.targets?.[0]?.geometry ?? null);
  const [found, setFound] = useState<{ geometry: string; value: DefaultDetector | null } | null>(null);
  useEffect(() => {
    if (geometry === "null") return;
    let live = true;
    void defaultDetector(JSON.parse(geometry) as Parameters<typeof defaultDetector>[0])
      .catch(() => null)
      .then((value) => {
        if (live) setFound({ geometry, value });
      });
    return () => {
      live = false;
    };
  }, [geometry]);
  if (geometry === "null") return null;
  return found?.geometry === geometry ? found.value : undefined;
}
