import type { CameraSpec, Candidate, EtendueScene, Iso3Schema, MotionReport, SceneSpec } from "@etendue/wasm";
import { type FrameTreeRuntime, type LightShapeLike, imageBorderPixels } from "@vitavision/three";
import {
  CameraFrustum,
  FrameAxes,
  FrameTree,
  LightGizmo,
  Robot,
  SceneCanvas,
  invalidateScene,
  useFrameTree,
} from "@vitavision/three-react";
import type { Playhead } from "@vitavision/workbench";
import { Axis3d, Box, Globe, Hexagon, Magnet, Move3d, Pyramid, Rotate3d } from "lucide-react";
import { type ReactNode, memo, useEffect, useMemo, useState } from "react";

import { meterWhite } from "../lighting/exposure";
import { useCellState } from "../lighting/cellLight";
import { PAINT_WHITE, brightestMatte, viewExposure, wallsKey } from "../lighting/viewExposure";
import { setGlowExposure } from "../lighting/displayMaterials";
import { robotDecorator } from "../lighting/robotFinish";
import { ViewKeyLight, environmentIntensity } from "../lighting/ViewLook";
import { useCellSolve, useMeterWalls, useWallsProbe } from "../lighting/useCellLight";
import { ExposureControl, ViewInfo } from "../lighting/LightingControls";
import { targetOptics } from "../lighting/material";
import { PhysicalLight, UniformAmbient, ViewerFill, WallsLight } from "../lighting/PhysicalLights";
import { ViewBackdrop } from "../lighting/ViewBackdrop";
import { ViewToneMapping } from "../lighting/viewTone";
import { ViewOcclusion } from "../lighting/ViewOcclusion";
import { hexagonStore, useHexagon } from "../simulate/hexagonStore";
import { useWallHover } from "../simulate/wallHover";
import { lighting, useLighting } from "../lighting/store";
import { laserPixelAngle, meterStripe } from "../lighting/stripeMeter";
import { previews } from "../preview/sharedPreviews";
import { BarDivider, IconToggle } from "./IconToggle";

import type { LoadedRobot } from "../io/load";
import type { Baked } from "../kernel/etendue";
import { cachedMeshLoader } from "../kernel/meshCache";
import { type Bodies, type PoseOverride, type PoseSource, showOverrides } from "../kernel/posed";
import type { JogStore } from "../motion/Workspace";
import { CandidateGlyphs } from "../scene/CandidateGlyphs";
import { type EstimateDrawing, Estimates } from "../scene/Estimates";
import { Gizmo, type GizmoOptions } from "../scene/Gizmo";
import { AreaLightFace } from "../scene/AreaLightFace";
import { AtFrame } from "../scene/AtFrame";
import { Annotations, annotationItems } from "../scene/Annotations";
import { groundInput } from "../scene/ground";
import { groundOf } from "../scene/plinth";
import { SectionView } from "../scene/SectionView";
import { ServiceEnvelope } from "../scene/ServiceEnvelope";
import { useViewAids } from "../scene/viewAids";
import { ViewAidsBar } from "./ViewAidsBar";
import { IlluminationStation } from "../scene/IlluminationStation";
import { MachinePlinth } from "../scene/MachinePlinth";
import { LaserSheet, type SheetTarget } from "../scene/LaserSheet";
import { frameVolume, lightObstacles, measuredFrames } from "../scene/framing";
import { CameraHousing, LaserHousing, RigMountPlate } from "../scene/RigHardware";
import { TargetSurface } from "../scene/TargetSurface";
import { TcpPath, type TcpPathData } from "../scene/TcpPath";
import { EnclosureWalls } from "../scene/EnclosureWalls";
import { usePartBoxes } from "../scene/partBounds";
import { PartMeshes } from "../scene/PartMeshes";
import { isSoftwareWebGL } from "../scene/softwareWebGL";
import { countRender } from "../state/renders";

/** Per kernel session: each camera's border rays and the model they were computed for. */
const rayCache = new WeakMap<EtendueScene, Map<string, { key: string; rays: Float64Array }>>();

/**
 * The view's canvas: the cell in a studio backdrop (`lighting/ViewBackdrop.tsx`; the canvas's own
 * colour shows only past it), lit by the cell's light (no built-in lights),
 * with the view's display aids (`lighting/ViewLook.tsx`): soft shadows from its key light and a
 * room environment for metal to reflect, both off on software WebGL; its exposure;
 * `ViewToneMapping` replaces the tone mapping with AgX.
 */
function canvasProps(exposure: number, software: boolean) {
  return {
    lighting: "none",
    shadows: software ? false : "soft",
    environment: software ? "none" : "room",
    environmentIntensity: environmentIntensity(exposure),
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

/** The rigs fixed in the cell: not carried by a robot. */
function fixedRigIds(scene: SceneSpec): string[] {
  const robots = (scene.robots ?? []).map((r) => r.id);
  return (scene.rigs ?? [])
    .filter((rig) => !robots.some((r) => rig.parent === r || rig.parent.startsWith(`${r}/`)))
    .map((rig) => rig.id);
}

/**
 * Meter the cell's light on its targets (`lighting/exposure.ts`) and its lasers' stripes
 * (`lighting/stripeMeter.ts`) for the shared exposure, and the brightest matte surface for the
 * view's own (`lighting/viewExposure.ts`).
 */
function useMeter(current: Baked) {
  const { scene } = current.loaded;
  useCellSolve(current);
  const walls = useMeterWalls(current);
  const { patches } = useCellState();
  // While the enclosure's solve is due, the meter keeps what it showed.
  const metered = useMemo(() => {
    if (walls.stale) return undefined;
    const meter = (albedo?: number) =>
      meterWhite(
        scene.lights ?? [],
        scene.targets ?? [],
        current.baked,
        scene.ambient?.radiance ?? 0,
        walls.walls,
        albedo,
      );
    return { white: meter(), brightest: brightestMatte(meter(PAINT_WHITE), wallsKey(patches)) };
  }, [scene, current.baked, walls, patches]);
  const stripe = useMemo(
    () => meterStripe(scene, sheetTargets(scene, current.session), current.baked),
    [scene, current.session, current.baked],
  );
  useEffect(() => {
    if (metered !== undefined)
      lighting.set({ metered: metered.white, brightest: metered.brightest, walls: walls.level });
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

/**
 * A robot in its meshes' own materials (the URDF's GLB colours), lit as everything else, in a
 * painted finish in this view; it casts and takes the key light's shadows. Its TCP's axes with `tcpAxes`.
 */
const RobotVisual = memo(function RobotVisual({ robot, tcpAxes }: { robot: LoadedRobot; tcpAxes: boolean }) {
  const tcp = robot.manifest.tcp_link;
  const axes = useMemo(() => (tcpAxes ? [tcp] : []), [tcpAxes, tcp]);
  // The view's finish (`lighting/robotFinish.ts`): its paint, textured, in its maker's livery
  // when its files draw it in one colour; the previews keep the meshes as loaded.
  const decorate = useMemo(() => robotDecorator(robot, isSoftwareWebGL()), [robot]);
  // Its axes are placed by the library's own `AtFrame` (`scene/AtFrame.tsx` says why a new tree
  // needs a new mount); it attaches its meshes again for every tree anyway.
  return (
    <Robot
      key={useFrameTree().root.uuid}
      id={robot.id}
      visuals={robot.manifest.visuals}
      resolve={robot.meshUrl}
      loader={cachedMeshLoader}
      axes={axes}
      materials="source"
      decorate={decorate}
      castShadow
      receiveShadow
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
  const local = options.space === "local";
  return (
    <div
      role="toolbar"
      aria-label="Gizmo"
      className="absolute top-2 left-2 z-10 flex items-center gap-0.5 rounded-panel border border-line bg-surface/90 p-0.5 shadow-sm"
    >
      <IconToggle
        label="Move (W)"
        hint="Move: drag the handle's arrows and planes (W)"
        pressed={options.mode === "translate"}
        onPressedChange={() => onChange({ ...options, mode: "translate" })}
        icon={<Move3d />}
      />
      <IconToggle
        label="Rotate (E)"
        hint="Rotate: drag the handle's rings (E)"
        pressed={options.mode === "rotate"}
        onPressedChange={() => onChange({ ...options, mode: "rotate" })}
        icon={<Rotate3d />}
      />
      <BarDivider />
      <IconToggle
        label="Local axes"
        hint={
          local
            ? "Gizmo axes: the frame's own. Press for the world's (Q)"
            : "Gizmo axes: the world's. Press for the frame's own (Q)"
        }
        pressed={local}
        onPressedChange={(on) => onChange({ ...options, space: on ? "local" : "world" })}
        icon={local ? <Box /> : <Globe />}
      />
      <IconToggle
        label="Snap"
        hint={options.snap ? "Snapping to 10 mm and 5°" : "Snap to 10 mm and 5°"}
        pressed={options.snap}
        onPressedChange={(snap) => onChange({ ...options, snap })}
        icon={<Magnet />}
      />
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
  const software = useMemo(() => isSoftwareWebGL(), []);
  // The camera under the pointer on the wall: its laser's fan is emphasised.
  const wallCamera = useWallHover();
  return (
    <>
      {loaded.robots.map((r) => (
        <RobotVisual key={r.id} robot={r} tcpAxes={showFrames} />
      ))}
      {showFrames &&
        [...(scene.frames ?? []), ...(scene.rigs ?? []), ...(scene.parts ?? [])].map((f) => (
          <AtFrame key={f.id} name={f.id}>
            <FrameAxes size={0.04} />
          </AtFrame>
        ))}
      {(scene.rigs ?? []).map((rig) => (
        <AtFrame key={`plate-${rig.id}`} name={rig.id}>
          <RigMountPlate rig={rig} cameras={scene.cameras ?? NO_CAMERAS} lasers={scene.lasers ?? []} />
        </AtFrame>
      ))}
      {(scene.cameras ?? []).map((c) => (
        <AtFrame key={c.id} name={c.id}>
          <CameraHousing camera={c} active={selected === c.id} onSelect={() => onSelect(c.id)} />
          {(showFrustums || selected === c.id) && (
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
          <LaserHousing laser={l} active={selected === l.id} onSelect={() => onSelect(l.id)} />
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
          <PhysicalLight light={l} software={software} />
          {l.shape.type === "annulus" || l.shape.type === "indirect_annular" ? (
            <IlluminationStation light={l} active={selected === l.id} onSelect={() => onSelect(l.id)} />
          ) : (
            <>
              <LightGizmo shape={l.shape as LightShapeLike} onSelect={() => onSelect(l.id)} />
              <AreaLightFace light={l} />
            </>
          )}
        </AtFrame>
      ))}
      <EnclosureWalls enclosures={scene.enclosures ?? []} />
      <PartMeshes parts={scene.parts ?? []} meshUrl={loaded.assetUrl ?? null} axes={!showFrames} />
      {(scene.targets ?? []).map((t) => (
        <AtFrame key={t.id} name={t.id}>
          <TargetSurface session={session} target={t} onSelect={() => onSelect(t.id)} />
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
  /** Hide viewport chrome (the gizmo bar and the view's bar) for presentation/video capture. */
  bare?: boolean | undefined;
  /** Optional orbit controls target forwarded to `SceneCanvas`. */
  target?: readonly [number, number, number] | undefined;
  children?: ReactNode;
}) {
  countRender("Viewport");
  const [options, setOptions] = useState<GizmoOptions>({ mode: "translate", space: "local", snap: false });
  const lightingState = useLighting();
  const hexagon = useHexagon();
  const [showFrustums, setShowFrustums] = useState(true);
  const [showFrames, setShowFrames] = useState(false);

  const { loaded, session, baked } = current;
  const { scene } = loaded;
  const rays = useBorderRays(session, scene.cameras ?? NO_CAMERAS);
  useMeter(current);
  const walls = useWallsProbe(current);
  const framing = useFraming(current);
  const partBoxes = usePartBoxes();
  // The shop floor, under a display plinth when nothing in the cell reaches below its mounting plane.
  const cell = useMemo(() => groundInput(scene, baked, partBoxes), [scene, baked, partBoxes]);
  const ground = useMemo(() => groundOf(cell), [cell]);
  const aids = useViewAids();
  // The section's axis and the envelopes: the cell's fixed rigs (a rig on a robot moves).
  const fixedRigs = useMemo(() => fixedRigIds(scene), [scene]);
  const axis = useMemo((): [number, number] => {
    const r = cell.rigs[0]?.at;
    if (r) return [r[0], r[1]];
    const b = cell.bases[0];
    return b ? [b[0], b[1]] : [0, 0];
  }, [cell]);
  const labels = useMemo(
    () => (aids.annotations ? annotationItems(scene, loaded.robots, partBoxes, new Set(baked.frames)) : []),
    [aids.annotations, scene, loaded.robots, partBoxes, baked.frames],
  );
  // The view keeps the target frame's exposure in a laser frame (the cameras' previews take the
  // laser's), capped below white for its brightest matte surface.
  const exposure = viewExposure(lightingState);
  const software = useMemo(() => isSoftwareWebGL(), []);
  const props = useMemo(() => canvasProps(exposure, software), [exposure, software]);
  // The library's emitters (a part's LEDs) glow at their level under the view's exposure.
  useEffect(() => setGlowExposure(exposure), [exposure]);
  const hasAmbient = (scene.ambient?.radiance ?? 0) > 0;
  const hasLights = (scene.lights ?? []).some((l) => l.power_w > 0) || hasAmbient;
  const hasLasers = (scene.lasers ?? []).length > 0;
  const enclosed = (scene.enclosures ?? []).length > 0;
  // A display aid where no walls bounce the light (or before they are solved): never in the previews.
  const fill = walls === null;

  return (
    <div className="relative h-full w-full">
      {!bare && gizmo && poses && <GizmoBar options={options} onChange={setOptions} />}
      {!bare && (
        <div
          role="toolbar"
          aria-label="View"
          className="absolute top-2 right-2 z-10 flex items-center gap-0.5 rounded-panel border border-line bg-surface/90 p-0.5 shadow-sm"
        >
          <IconToggle
            label="Frustums"
            hint={showFrustums ? "Camera frustums shown. Press to hide them" : "Show the cameras' frustums"}
            pressed={showFrustums}
            onPressedChange={setShowFrustums}
            icon={<Pyramid />}
          />
          <IconToggle
            label="Axes"
            hint={showFrames ? "Frame and part axes shown. Press to hide them" : "Show the axes of frames and parts"}
            pressed={showFrames}
            onPressedChange={setShowFrames}
            icon={<Axis3d />}
          />
          {hexagon.available && (
            <IconToggle
              label="Laser hexagon"
              hint={
                hexagon.open
                  ? "Laser hexagon inset shown. Press to hide it"
                  : "Show the laser hexagon: the polygon the laser lines close at the target"
              }
              pressed={hexagon.open}
              onPressedChange={(open) => hexagonStore.set({ open })}
              icon={<Hexagon />}
            />
          )}
          <BarDivider />
          <ViewAidsBar rig={fixedRigs.length > 0} />
          <BarDivider />
          <ExposureControl hasLights={hasLights} enclosed={enclosed} />
          <ViewInfo enclosed={enclosed} fill={fill} occlusion={!software} aids={!software} />
        </div>
      )}
      <SceneCanvas
        className="h-full w-full"
        onPointerMissed={() => onSelect(null)}
        label="Scene viewport"
        keyboard
        {...(target ? { target } : framing ? { eye: framing.eye, target: framing.target } : {})}
        {...props}
      >
        <ViewToneMapping exposure={exposure} />
        {!software && <ViewOcclusion />}
        {fill && <ViewerFill exposure={exposure} />}
        <ViewKeyLight scene={scene} baked={baked} exposure={exposure} shadows={!software} />
        <ViewBackdrop scene={scene} baked={baked} z={ground.floor} exposure={exposure} />
        {ground.plinth && <MachinePlinth plinth={ground.plinth} />}
        {aids.section && <SectionView axis={axis} />}
        {(!hasLights || hasAmbient) && <UniformAmbient ambient={scene.ambient} />}
        {walls && <WallsLight sh={walls} />}
        <FrameTree baked={baked} playhead={playhead} onRuntime={onRuntime}>
          <PoseOverrides overrides={overrides} jogStore={jogStore} bodies={bodies} />
          {labels.length > 0 && <Annotations items={labels} />}
          {aids.envelope &&
            fixedRigs.map((id) => (
              <AtFrame key={`envelope-${id}`} name={id}>
                <ServiceEnvelope radius={aids.envelopeRadius} />
              </AtFrame>
            ))}
          <SceneEntities
            current={current}
            rays={rays}
            selected={selected}
            onSelect={onSelect}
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
