import type { CameraSpec, Candidate, EtendueScene, Iso3Schema, MotionReport, SceneSpec } from "@etendue/wasm";
import { type FrameTreeRuntime, type LightShapeLike, imageBorderPixels } from "@vitavision/three";
import {
  AtFrame,
  CameraFrustum,
  FrameAxes,
  FrameTree,
  LightGizmo,
  Robot,
  SceneCanvas,
  invalidateScene,
  useFrameTree,
} from "@vitavision/three-react";
import { SegmentedControl, ToggleChip } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { type ReactNode, memo, useEffect, useMemo, useState } from "react";

import { meterWhite } from "../lighting/exposure";
import { useCellSolve, useMeterWalls } from "../lighting/useCellLight";
import { ExposureControl, LightingModeControl } from "../lighting/LightingControls";
import { targetOptics } from "../lighting/material";
import { PhysicalFloor, PhysicalLight, UniformAmbient, ViewerFill, WallsFill } from "../lighting/PhysicalLights";
import { useWallHover } from "../simulate/wallHover";
import { type LightingMode, exposureOf, lighting, stationScale, useLighting } from "../lighting/store";
import { laserPixelAngle, meterStripe } from "../lighting/stripeMeter";
import { previews } from "../preview/sharedPreviews";

import type { LoadedRobot } from "../io/load";
import type { Baked } from "../kernel/etendue";
import { cachedMeshLoader } from "../kernel/meshCache";
import { type Bodies, type PoseOverride, type PoseSource, showOverrides } from "../kernel/posed";
import type { JogStore } from "../motion/Workspace";
import { AnnulusGizmo } from "../scene/AnnulusGizmo";
import { CandidateGlyphs } from "../scene/CandidateGlyphs";
import { type EstimateDrawing, Estimates } from "../scene/Estimates";
import { Gizmo, type GizmoOptions } from "../scene/Gizmo";
import { IlluminationStation } from "../scene/IlluminationStation";
import { LaserSheet, type SheetTarget } from "../scene/LaserSheet";
import { frameVolume, lightObstacles, measuredFrames } from "../scene/framing";
import { CameraHousing, LaserHousing, RigMountPlate } from "../scene/RigHardware";
import { TargetSurface } from "../scene/TargetSurface";
import { TcpPath, type TcpPathData } from "../scene/TcpPath";
import { EnclosureWalls } from "../scene/EnclosureWalls";
import { PartMeshes } from "../scene/PartMeshes";
import { isSoftwareWebGL, studioCanvasProps, WorkcellEnvironment } from "../scene/WorkcellEnvironment";
import { countRender } from "../state/renders";

/** Per kernel session: each camera's border rays and the model they were computed for. */
const rayCache = new WeakMap<EtendueScene, Map<string, { key: string; rays: Float64Array }>>();

/** The canvas of the physical style: a dark room, the cell's light only, its exposure. */
function physicalCanvasProps(exposure: number) {
  return {
    lighting: "none",
    shadows: false,
    environment: "none",
    background: "rgb(14, 15, 17)",
    toneMapping: "neutral",
    exposure,
    grid: 0,
  } as const;
}

/** The planar targets a laser sheet stops on and draws its stripe on. */
function sheetTargets(scene: SceneSpec, session: EtendueScene): SheetTarget[] {
  return (scene.targets ?? []).flatMap((t) => {
    if (t.geometry.type === "printed" && t.geometry.target.kind === "puzzlepole") return [];
    let extent: [number, number] | undefined;
    try {
      extent = session.targetExtent(t.id);
    } catch {
      return [];
    }
    return extent ? [{ id: t.id, half: [extent[0] / 2, extent[1] / 2], white: targetOptics(t.surface).white }] : [];
  });
}

/** The table a laser sheet stops on: the plane of the lowest robot base, if the cell has a robot. */
function tablePlane(scene: SceneSpec): number | null {
  const robots = (scene.robots ?? []).filter((r) => r.parent === "world");
  return robots.length > 0 ? Math.min(...robots.map((r) => r.parent_se3_self.translation[2])) : null;
}

/**
 * Meter the cell's light on its targets (`lighting/exposure.ts`) and its lasers' stripes
 * (`lighting/stripeMeter.ts`) for the shared exposure.
 */
function useMeter(current: Baked) {
  const { scene } = current.loaded;
  useCellSolve(current);
  const walls = useMeterWalls(current);
  // While the enclosure's solve is due, the meter keeps what it showed.
  const metered = useMemo(
    () =>
      walls.stale
        ? undefined
        : meterWhite(scene.lights ?? [], scene.targets ?? [], current.baked, scene.ambient?.radiance ?? 0, walls.walls),
    [scene, current.baked, walls],
  );
  const stripe = useMemo(
    () => meterStripe(scene, sheetTargets(scene, current.session), current.baked),
    [scene, current.session, current.baked],
  );
  useEffect(() => {
    if (metered !== undefined) lighting.set({ metered, walls: walls.level });
  }, [metered, walls.level]);
  useEffect(() => lighting.set({ stripe }), [stripe]);
}

/**
 * The view's opening framing (`scene/framing.ts`), computed when the cell opens and again only
 * when its frames change, so an edit does not move the view.
 */
function useFraming(current: Baked) {
  const key = current.baked.frames.join("\n");
  const [state, setState] = useState(() => ({
    key,
    framing: frameVolume(current.baked, measuredFrames(current.loaded.scene), lightObstacles(current.loaded.scene)),
  }));
  if (state.key !== key) {
    // Adjusting state while rendering, as React prescribes for state derived from a changed prop.
    const next = {
      key,
      framing: frameVolume(current.baked, measuredFrames(current.loaded.scene), lightObstacles(current.loaded.scene)),
    };
    setState(next);
    return next.framing;
  }
  return state.framing;
}

/**
 * Border rays of every camera, from the kernel's back-projection (distortion included). A
 * camera's rays are computed again only when its model or image size changes, not when it or
 * anything else moves.
 */
function useBorderRays(session: EtendueScene, cameras: readonly CameraSpec[]): Map<string, Float64Array> {
  return useMemo(() => {
    let cache = rayCache.get(session);
    if (!cache) rayCache.set(session, (cache = new Map<string, { key: string; rays: Float64Array }>()));
    const rays = new Map<string, Float64Array>();
    for (const c of cameras) {
      const key = JSON.stringify([c.params, c.resolution]);
      let hit = cache.get(c.id);
      if (hit?.key !== key) {
        hit = { key, rays: session.backprojectPixels(c.id, imageBorderPixels(c.resolution[0], c.resolution[1], 8)) };
        cache.set(c.id, hit);
      }
      rays.set(c.id, hit.rays);
    }
    return rays;
  }, [session, cameras]);
}

const RobotVisual = memo(function RobotVisual({
  robot,
  tcp,
  studioStyle,
  castShadow,
}: {
  robot: LoadedRobot;
  tcp: string;
  studioStyle: boolean;
  castShadow: boolean;
}) {
  const axes = useMemo(() => (studioStyle ? [] : [tcp]), [studioStyle, tcp]);
  return (
    <Robot
      id={robot.id}
      visuals={robot.manifest.visuals}
      resolve={robot.meshUrl}
      loader={cachedMeshLoader}
      axes={axes}
      materials={studioStyle ? "source" : "theme"}
      castShadow={castShadow}
      receiveShadow={false}
    />
  );
});

/** Draw `overrides` (an edit in progress) and live `jogStore` poses over the baked poses. */
function PoseOverrides({
  overrides,
  jogStore,
  bodies,
}: {
  overrides: readonly PoseOverride[];
  jogStore?: JogStore | undefined;
  bodies: Bodies;
}) {
  const runtime = useFrameTree();
  useEffect(() => {
    const apply = () => {
      const jogOv = jogStore?.get()?.overrides;
      const combined =
        jogOv && jogOv.length > 0 ? (overrides.length === 0 ? jogOv : [...overrides, ...jogOv]) : overrides;
      showOverrides(runtime, combined, bodies);
      // Sensor images draw on their own schedule: wake them.
      invalidateScene(runtime);
      previews.invalidateAll();
    };
    apply();
    return jogStore ? jogStore.subscribe(apply) : undefined;
  }, [runtime, overrides, jogStore, bodies]);
  return null;
}

/** The selected entity's handle in the viewport: where it is drawn and what it moves. */
export interface GizmoTarget {
  /** The frame the handle sits on. */
  frame: string;
  /** The parent frame of the placement it edits. */
  parent: string;
  /** The placement as shown (or thunk read on drag start). */
  placement: Iso3Schema | (() => Iso3Schema);
  onPreview: (placement: Iso3Schema) => void;
  onCommit: () => void;
  onCancel: () => void;
}

/** Whether a key event belongs to a text field. */
function inField(e: KeyboardEvent): boolean {
  const t = e.target as HTMLElement | null;
  return t !== null && (t.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(t.tagName));
}

/** The gizmo's mode, space and snap, with W (move), E (rotate), Q (local/world) outside fields. */
function GizmoBar({ options, onChange }: { options: GizmoOptions; onChange: (o: GizmoOptions) => void }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey || inField(e)) return;
      const key = e.key.toLowerCase();
      if (key === "w") onChange({ ...options, mode: "translate" });
      else if (key === "e") onChange({ ...options, mode: "rotate" });
      else if (key === "q") onChange({ ...options, space: options.space === "local" ? "world" : "local" });
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [options, onChange]);
  return (
    <div className="absolute top-2 left-2 z-10 flex items-center gap-1.5 rounded-panel border border-line bg-surface/90 p-1 shadow-sm">
      <SegmentedControl
        aria-label="Gizmo mode"
        value={options.mode}
        options={[
          { value: "translate", label: "Move (W)" },
          { value: "rotate", label: "Rotate (E)" },
        ]}
        onValueChange={(v) => (v === "translate" || v === "rotate") && onChange({ ...options, mode: v })}
      />
      <ToggleChip
        checked={options.space === "local"}
        onCheckedChange={(local) => onChange({ ...options, space: local ? "local" : "world" })}
        title="Gizmo axes: the frame's own (on) or the world's (off); Q toggles"
      >
        Local
      </ToggleChip>
      <ToggleChip
        checked={options.snap}
        onCheckedChange={(snap) => onChange({ ...options, snap })}
        title="Snap to 10 mm and 5°"
      >
        Snap
      </ToggleChip>
    </div>
  );
}

const NONE: readonly PoseOverride[] = [];
const NO_BODIES: Bodies = new Map();
const NO_CAMERAS: readonly CameraSpec[] = [];

/** The 3D scene: textured industrial workcell, robots, rigs, cameras, lasers, lights, targets. */
const SceneEntities = memo(function SceneEntities({
  current,
  rays,
  selected,
  onSelect,
  studioStyle,
  mode,
  laserFrame,
  showFrustums,
  showFrames,
  candidates,
  estimate,
}: {
  current: Baked;
  rays: Map<string, Float64Array>;
  selected: string | null;
  onSelect: (id: string | null) => void;
  studioStyle: boolean;
  mode: LightingMode;
  /** Whether the lasers draw their stripes (a laser frame). */
  laserFrame: boolean;
  showFrustums: boolean;
  showFrames: boolean;
  candidates: readonly Candidate[] | null | undefined;
  estimate: EstimateDrawing | null | undefined;
}) {
  const { loaded, session, baked } = current;
  const { scene } = loaded;
  const selectedFrame = selected !== null && baked.frames.includes(selected) ? selected : null;
  const targets = useMemo(() => sheetTargets(scene, session), [scene, session]);
  const table = useMemo(() => tablePlane(scene), [scene]);
  const physical = mode === "physical";
  const software = useMemo(() => isSoftwareWebGL(), []);
  const lightingState = useLighting();
  const dim = physical ? stationScale(lightingState) : 1;
  // The camera under the pointer on the wall: its laser's fan is emphasised.
  const wallCamera = useWallHover();
  return (
    <>
      {loaded.robots.map((r) => (
        <RobotVisual
          key={r.id}
          robot={r}
          tcp={r.manifest.tcp_link}
          studioStyle={studioStyle}
          castShadow={studioStyle}
        />
      ))}
      {(showFrames || !studioStyle) &&
        [...(scene.frames ?? []), ...(scene.rigs ?? []), ...(scene.parts ?? [])].map((f) => (
          <AtFrame key={f.id} name={f.id}>
            <FrameAxes size={0.04} />
          </AtFrame>
        ))}
      {studioStyle &&
        (scene.rigs ?? []).map((rig) => (
          <AtFrame key={`plate-${rig.id}`} name={rig.id}>
            <RigMountPlate rig={rig} cameras={scene.cameras ?? NO_CAMERAS} lasers={scene.lasers ?? []} />
          </AtFrame>
        ))}
      {(scene.cameras ?? []).map((c) => (
        <AtFrame key={c.id} name={c.id}>
          {studioStyle && <CameraHousing camera={c} active={selected === c.id} onSelect={() => onSelect(c.id)} />}
          {(showFrustums || selected === c.id || !studioStyle) && (
            <CameraFrustum
              borderRays={rays.get(c.id)!}
              depth={0.12}
              active={selected === c.id}
              onSelect={() => onSelect(c.id)}
            />
          )}
        </AtFrame>
      ))}
      {(scene.lasers ?? []).map((l) => (
        <AtFrame key={l.id} name={l.id}>
          {studioStyle && <LaserHousing laser={l} active={selected === l.id} onSelect={() => onSelect(l.id)} />}
          <LaserSheet
            laser={l}
            targets={targets}
            tableZ={table}
            stripe={laserFrame}
            pixelAngle={laserPixelAngle(scene, l)}
            active={selected === l.id || (l.camera != null && l.camera === wallCamera)}
            onSelect={() => onSelect(l.id)}
          />
        </AtFrame>
      ))}
      {(scene.lights ?? []).map((l) => (
        <AtFrame key={l.id} name={l.id}>
          {physical && <PhysicalLight light={l} software={software} scale={dim} />}
          {studioStyle && (l.shape.type === "annulus" || l.shape.type === "indirect_annular") ? (
            <IlluminationStation
              light={l}
              active={selected === l.id}
              onSelect={() => onSelect(l.id)}
              physical={physical}
            />
          ) : l.shape.type === "annulus" || l.shape.type === "indirect_annular" ? (
            <AnnulusGizmo
              inner={l.shape.inner_radius_m}
              outer={l.shape.outer_radius_m}
              onSelect={() => onSelect(l.id)}
            />
          ) : (
            <LightGizmo shape={l.shape as LightShapeLike} onSelect={() => onSelect(l.id)} />
          )}
        </AtFrame>
      ))}
      <EnclosureWalls enclosures={scene.enclosures ?? []} />
      <PartMeshes parts={scene.parts ?? []} meshUrl={loaded.assetUrl ?? null} axes={!(showFrames || !studioStyle)} />
      {(scene.targets ?? []).map((t) => (
        <AtFrame key={t.id} name={t.id}>
          <TargetSurface session={session} target={t} studioStyle={studioStyle} onSelect={() => onSelect(t.id)} />
          {selected === t.id && <FrameAxes size={0.06} />}
        </AtFrame>
      ))}
      {candidates && candidates.length > 0 && (
        <AtFrame name="world">
          <CandidateGlyphs candidates={candidates} />
        </AtFrame>
      )}
      {estimate && <Estimates drawing={estimate} rays={rays} />}
      {selectedFrame && (
        <AtFrame name={selectedFrame}>
          <FrameAxes size={0.1} />
        </AtFrame>
      )}
    </>
  );
});

export function Viewport({
  current,
  playhead,
  selected,
  onSelect,
  onRuntime,
  candidates,
  overrides = NONE,
  jogStore,
  bodies = NO_BODIES,
  poses = null,
  gizmo = null,
  paths,
  estimate = null,
  bare = false,
  target,
  children,
}: {
  current: Baked;
  playhead: Playhead;
  selected: string | null;
  onSelect: (id: string | null) => void;
  onRuntime: (runtime: FrameTreeRuntime) => void;
  candidates?: readonly Candidate[] | null | undefined;
  overrides?: readonly PoseOverride[] | undefined;
  jogStore?: JogStore | undefined;
  bodies?: Bodies | undefined;
  poses?: PoseSource | null | undefined;
  gizmo?: GizmoTarget | null | undefined;
  paths?:
    | { data: TcpPathData[]; report: MotionReport | null; current: number; onSeek: (k: number) => void }
    | undefined;
  estimate?: EstimateDrawing | null | undefined;
  /** Hide viewport chrome (gizmo bar and view style HUD) for presentation/video capture. */
  bare?: boolean | undefined;
  /** Optional orbit controls target forwarded to `SceneCanvas`. */
  target?: readonly [number, number, number] | undefined;
  children?: ReactNode;
}) {
  countRender("Viewport");
  const [options, setOptions] = useState<GizmoOptions>({ mode: "translate", space: "local", snap: false });
  const lightingState = useLighting();
  const [showFrustums, setShowFrustums] = useState(true);
  const [showFrames, setShowFrames] = useState(false);

  const { loaded, session, baked } = current;
  const { scene } = loaded;
  const rays = useBorderRays(session, scene.cameras ?? NO_CAMERAS);
  useMeter(current);
  const framing = useFraming(current);
  const table = useMemo(() => tablePlane(scene), [scene]);
  // A bare view (presentation and video capture) is always lit for pictures.
  const mode: LightingMode = bare && lightingState.mode === "schematic" ? "presentation" : lightingState.mode;
  const studioStyle = mode !== "schematic";
  const exposure = exposureOf(lightingState);
  const canvasProps = useMemo(
    () => (mode === "physical" ? physicalCanvasProps(exposure) : mode === "presentation" ? studioCanvasProps() : {}),
    [mode, exposure],
  );
  const hasAmbient = (scene.ambient?.radiance ?? 0) > 0;
  const hasLights = (scene.lights ?? []).some((l) => l.power_w > 0) || hasAmbient;
  const hasLasers = (scene.lasers ?? []).length > 0;

  return (
    <div className="relative h-full w-full">
      {!bare && gizmo && poses && <GizmoBar options={options} onChange={setOptions} />}
      {!bare && (
        <div className="absolute top-2 right-2 z-10 flex items-center gap-1.5 rounded-panel border border-line bg-surface/90 p-1 shadow-sm">
          <LightingModeControl />
          <ToggleChip checked={showFrustums} onCheckedChange={setShowFrustums} title="Show camera optical frustums">
            Frustums
          </ToggleChip>
          <ToggleChip
            checked={showFrames}
            onCheckedChange={setShowFrames}
            title="Show coordinate axes on frames and parts"
          >
            Axes
          </ToggleChip>
        </div>
      )}
      {!bare && mode === "physical" && (
        <div className="absolute top-12 right-2 z-10 rounded-panel border border-line bg-surface/90 p-1 shadow-sm">
          <ExposureControl hasLights={hasLights} enclosed={(scene.enclosures ?? []).length > 0} />
        </div>
      )}
      <SceneCanvas
        className="h-full w-full"
        onPointerMissed={() => onSelect(null)}
        label="Scene viewport"
        keyboard
        {...(target ? { target } : framing ? { eye: framing.eye, target: framing.target } : {})}
        {...canvasProps}
      >
        {mode === "presentation" && <WorkcellEnvironment scene={scene} />}
        {mode === "physical" && <ViewerFill exposure={exposure} />}
        {mode === "physical" && <PhysicalFloor z={table ?? 0} />}
        {mode === "physical" && (!hasLights || hasAmbient) && <UniformAmbient ambient={scene.ambient} />}
        {mode === "physical" && lightingState.walls !== null && <WallsFill irradiance={lightingState.walls} />}
        <FrameTree baked={baked} playhead={playhead} onRuntime={onRuntime}>
          <PoseOverrides overrides={overrides} jogStore={jogStore} bodies={bodies} />
          <SceneEntities
            current={current}
            rays={rays}
            selected={selected}
            onSelect={onSelect}
            studioStyle={studioStyle}
            mode={mode}
            laserFrame={hasLasers && lightingState.frame === "laser"}
            showFrustums={showFrustums}
            showFrames={showFrames}
            candidates={candidates}
            estimate={estimate}
          />
        </FrameTree>
        {paths?.data.map((p, i) => (
          // eslint-disable-next-line react/no-array-index-key
          <TcpPath key={i} data={p} report={paths.report} current={paths.current} onSeek={paths.onSeek} />
        ))}
        {!bare && gizmo && poses && (
          <Gizmo
            frame={gizmo.frame}
            parent={gizmo.parent}
            placement={gizmo.placement}
            poses={poses}
            options={options}
            onPreview={gizmo.onPreview}
            onCommit={gizmo.onCommit}
            onCancel={gizmo.onCancel}
          />
        )}
        {children}
      </SceneCanvas>
    </div>
  );
}
