/**
 * Full-bleed presentation view (`?present=1`) for deterministic video & WebP media capture.
 * Exposes `window.__etenduePresent` so capture scripts can orbit the 3D camera, scrub the
 * playhead, set captions, or load custom preview scenes cleanly.
 */

import { type ViewAids, setViewAids } from "../scene/viewAids";
import type { BakedScenario, ScenarioSpec, SceneSpec } from "@etendue/wasm";
import { useThree } from "@react-three/fiber";
import type { FrameTreeRuntime } from "@vitavision/three";
import { createPlayhead } from "@vitavision/workbench";
import { useEffect, useMemo, useRef, useState } from "react";
import type * as THREE from "three";
import library from "virtual:etendue-robots";

import { type Baked, bakeScene, bakedFromPreview } from "../kernel/etendue";
import { bodyPoses, posed } from "../kernel/posed";
import { Viewport } from "../panels/Viewport";
import { Studio, initialExample, useStudio } from "../state/studio";
import { capturePreviews } from "./capturePreviews";

export interface PresentOrbitSpec {
  azimuthDeg: number;
  elevationDeg: number;
  radius: number;
  target: [number, number, number];
}

export interface PresentCaption {
  eyebrow?: string;
  title: string;
  subtitle?: string;
}

export interface PresentController {
  setPose: (k: number) => void;
  setOrbit: (opts: Partial<PresentOrbitSpec>) => void;
  setCaption: (caption: PresentCaption | null) => void;
  loadPreview: (label: string, scene: SceneSpec, baked: BakedScenario) => void;
  /**
   * Load a scene and scenario; `assetBase` (a URL ending in `/`) resolves the meshes the scene
   * names relative to itself (its parts), which are otherwise not drawn.
   */
  loadWorkcell: (label: string, scene: SceneSpec, scenario: ScenarioSpec | null, assetBase?: string) => Promise<void>;
  setLightPattern: (lightId: string, sectorWeights: number[] | null) => void;
  sampleCount: () => number;
  /** Turn the 3-D view's explanatory aids on or off (`scene/viewAids.ts`). */
  setViewAids: (aids: Partial<ViewAids>) => void;
  /** Every camera's preview at the current sample, through the studio's preview renderer, as PNG data URLs. */
  previewImages: () => Promise<Record<string, string>>;
}

declare global {
  interface Window {
    __etenduePresent?: PresentController;
  }
}

const DEFAULT_ORBIT: PresentOrbitSpec = {
  azimuthDeg: 38,
  elevationDeg: 26,
  radius: 1.45,
  target: [0.3, 0, 0.25],
};

function PresentOrbit({ orbit }: { orbit: PresentOrbitSpec }) {
  const { camera, controls, invalidate } = useThree((s) => ({
    camera: s.camera,
    controls: s.controls as { target?: THREE.Vector3; update?: () => void } | null,
    invalidate: s.invalidate,
  }));

  useEffect(() => {
    const az = (orbit.azimuthDeg * Math.PI) / 180;
    const el = (orbit.elevationDeg * Math.PI) / 180;
    const tx = orbit.target[0];
    const ty = orbit.target[1];
    const tz = orbit.target[2];
    const cosEl = Math.cos(el);
    // Z-up workcell spherical coordinates.
    camera.up.set(0, 0, 1);
    camera.position.set(
      tx + orbit.radius * cosEl * Math.cos(az),
      ty + orbit.radius * cosEl * Math.sin(az),
      tz + orbit.radius * Math.sin(el),
    );
    if (controls?.target) {
      controls.target.set(tx, ty, tz);
      controls.update?.();
    } else {
      camera.lookAt(tx, ty, tz);
    }
    invalidate();
  }, [camera, controls, invalidate, orbit]);

  return null;
}

export function PresentView() {
  const [studio] = useState(() => new Studio(createPlayhead(1, 0.01)));
  const state = useStudio(studio);
  const [runtime, setRuntime] = useState<FrameTreeRuntime | null>(null);
  const runtimeRef = useRef<FrameTreeRuntime | null>(null);
  useEffect(() => {
    runtimeRef.current = runtime;
  }, [runtime]);
  const [customPreview, setCustomPreview] = useState<Baked | null>(null);
  const customRef = useRef<Baked | null>(null);
  const [orbit, setOrbit] = useState<PresentOrbitSpec>(DEFAULT_ORBIT);
  const [caption, setCaption] = useState<PresentCaption | null>(null);

  useEffect(() => {
    studio.start(initialExample());
    return () => studio.dispose();
  }, [studio]);

  useEffect(() => () => customRef.current?.session.free(), []);

  const shown = customPreview ?? state.current;
  const playhead = studio.playhead;
  const poses = useMemo(() => (runtime ? posed(runtime, [], new Map()) : null), [runtime]);
  const bodyPose = useMemo(() => (poses ? bodyPoses(poses, new Map()) : null), [poses]);

  useEffect(() => {
    window.__etenduePresent = {
      setPose: (k) => playhead.set(k),
      setOrbit: (opts) => setOrbit((o) => ({ ...o, ...opts })),
      setCaption: (next) => setCaption(next),
      setViewAids: (aids) => setViewAids(aids),
      loadPreview: (label, scene, baked) => {
        const next = bakedFromPreview(label, scene, baked);
        customRef.current?.session.free();
        customRef.current = next;
        playhead.setTimeline(next.baked.samples.length, next.baked.dt);
        playhead.set(0);
        setCustomPreview(next);
      },
      loadWorkcell: async (label, scene, scenario, assetBase) => {
        const sceneRobots = scene.robots ?? [];
        const robots = await Promise.all(
          sceneRobots.map((r) => {
            const match =
              library.find((item) => item.manifest === r.manifest || item.id === r.id) ??
              library.find((item) => r.manifest.includes(item.id));
            return studio.loadLibraryRobot(match?.manifest ?? r.manifest, r.id);
          }),
        );
        const next = await bakeScene({
          label,
          scene,
          scenario,
          robots,
          origin: null,
          scenarioOrigin: null,
          ...(assetBase !== undefined && { assetUrl: (path: string) => new URL(path, assetBase).href }),
        });
        customRef.current?.session.free();
        customRef.current = next;
        playhead.setTimeline(next.baked.samples.length, next.baked.dt);
        playhead.set(0);
        setCustomPreview(next);
      },
      setLightPattern: (lightId, sectorWeights) => {
        setCustomPreview((prev) => {
          const base = prev ?? studio.get().current;
          if (!base) return prev;
          const lights = (base.loaded.scene.lights ?? []).map((l) => {
            if (l.id !== lightId || l.shape.type !== "indirect_annular") return l;
            const nextShape = { ...l.shape };
            if (sectorWeights === null) delete nextShape.sector_weights;
            else nextShape.sector_weights = sectorWeights;
            return { ...l, shape: nextShape };
          });
          return {
            ...base,
            loaded: { ...base.loaded, scene: { ...base.loaded.scene, lights } },
          };
        });
      },
      sampleCount: () => (customRef.current ?? studio.get().current)?.baked.samples.length ?? 0,
      previewImages: async () => {
        const current = customRef.current ?? studio.get().current;
        const tree = runtimeRef.current;
        return current && tree ? capturePreviews(current, tree, playhead) : {};
      },
    };
    return () => {
      delete window.__etenduePresent;
    };
  }, [playhead, studio]);

  const ready = shown !== null && runtime !== null ? "1" : "0";

  return (
    <div className="relative h-screen w-screen overflow-hidden bg-canvas" data-present-ready={ready}>
      {shown && (
        <Viewport
          current={shown}
          playhead={playhead}
          selected={null}
          onSelect={() => {}}
          onRuntime={setRuntime}
          poses={bodyPose}
          target={orbit.target}
          bare
        >
          <PresentOrbit orbit={orbit} />
        </Viewport>
      )}
      {caption && (
        <div className="pointer-events-none absolute top-6 left-6 max-w-xl rounded-panel border border-line bg-surface/90 px-4 py-3 text-fg shadow-lg backdrop-blur-md">
          {caption.eyebrow && (
            <div className="text-[11px] font-medium uppercase tracking-wider text-signal">{caption.eyebrow}</div>
          )}
          <div className="mt-0.5 text-lg font-semibold tracking-tight">{caption.title}</div>
          {caption.subtitle && <div className="mt-1 text-xs text-fg-muted">{caption.subtitle}</div>}
        </div>
      )}
    </div>
  );
}
