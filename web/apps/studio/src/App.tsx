import { type FrameTreeRuntime, type Iso3, invertIso3 } from "@vitavision/three";
import { Button, ConfirmDialog, Empty, SegmentedControl } from "@vitavision/ui";
import {
  AppShell,
  PlaybackBar,
  type PlaybackMarker,
  Toaster,
  createPlayhead,
  toast,
  usePlaybackClock,
} from "@vitavision/workbench";
import { Activity, Box, Camera, Minimize2 } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import library from "virtual:etendue-robots";

import type { LibraryItem } from "@etendue/wasm";
import type { Cell } from "./io/project";
import { fileUrl, isTauri } from "./io/tauri";
import { expandRig } from "./kernel/etendue";
import { type Bodies, type PoseOverride, bodyPoses, posed } from "./kernel/posed";
import { pickAnyImport, readText } from "./kernel/real";
import { scenarioFromPoses } from "./kernel/native";
import { StationPresetsPanel } from "./library/ComponentEditors";
import { useLibraryWorkspace } from "./library/Workspace";
import { useMotionWorkspace } from "./motion/Workspace";
import { fromItem as headFromItem, placement as headPlacement } from "./optics/design";
import { useOpticsWorkspace } from "./optics/Workspace";
import { useRigsWorkspace } from "./rigs/Workspace";
import { IDENTITY, addEntity, applyLayout, newEntity, newIndirectStation, newLightTable, uniqueId } from "./scene/edit";
import { useSetupWorkspace } from "./setup/Workspace";
import { type SimulateSource, useSimulateWorkspace } from "./simulate/Workspace";
import { useCellBuilder } from "./cell/CellBuilder";
import { CameraGrid } from "./panels/CameraGrid";
import { CellDialog } from "./panels/CellDialog";
import { ErrorBoundary } from "./panels/ErrorBoundary";
import { exportsOf } from "./panels/exports";
import { type CheckResult, ProjectCheckDialog, exportMotionToFolder, runProjectCheck } from "./panels/NativeTools";
import { Header, type Mode } from "./panels/Header";
import { Viewport } from "./panels/Viewport";
import { CalibrationRunner } from "./state/calibrationRun";
import { RealRunner } from "./state/realRun";
import { DatasetRunner } from "./state/datasetRun";
import { useUnsavedGuard } from "./state/guard";
import { useEditShortcuts } from "./state/shortcuts";
import { Studio, initialExample, useStudio } from "./state/studio";
import { countRender } from "./state/renders";
import { KernelError } from "./panels/KernelError";

/** A value that belongs to one opened document: it resets when another one opens. */
interface Scoped<T> {
  opened: number;
  value: T;
}

const MODE_KEY = "etendue-studio:mode";
const LIBRARY_TAB_KEY = "etendue-studio:library-tab";
const NO_OVERRIDES: readonly PoseOverride[] = [];
const NO_CELLS: readonly Cell[] = [];

type LibraryTab = "components" | "head" | "rig" | "stations";
type SceneDock = "none" | "images" | "motion";

const MODES: Mode[] = ["library", "scene", "simulate"];

function storedLibraryTab(): LibraryTab {
  try {
    const t = localStorage.getItem(LIBRARY_TAB_KEY);
    if (t === "components" || t === "head" || t === "rig" || t === "stations") return t;
  } catch {
    // Storage may be unavailable.
  }
  return "components";
}

function parseInitialState(): {
  mode: Mode;
  libraryTab: LibraryTab;
  sceneDock: SceneDock;
  simSource: SimulateSource;
} {
  let raw: string | null = null;
  try {
    raw = new URLSearchParams(window.location.search).get("mode") ?? localStorage.getItem(MODE_KEY);
  } catch {
    raw = null;
  }
  switch (raw) {
    case "optics":
      return { mode: "library", libraryTab: "head", sceneDock: "none", simSource: "synthetic" };
    case "rigs":
      return { mode: "library", libraryTab: "rig", sceneDock: "none", simSource: "synthetic" };
    case "library":
      return { mode: "library", libraryTab: storedLibraryTab(), sceneDock: "none", simSource: "synthetic" };
    case "motion":
      return { mode: "scene", libraryTab: "components", sceneDock: "motion", simSource: "synthetic" };
    case "images":
      return { mode: "scene", libraryTab: "components", sceneDock: "images", simSource: "synthetic" };
    case "dataset":
      return { mode: "simulate", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
    case "real":
      return { mode: "simulate", libraryTab: "components", sceneDock: "none", simSource: "real" };
    case "simulate":
      return { mode: "simulate", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
    default:
      return { mode: "scene", libraryTab: "components", sceneDock: "none", simSource: "synthetic" };
  }
}

/** The workspaces where Undo, Redo and Save act on the open cell. */
const SCENE_MODES: readonly Mode[] = ["scene", "simulate"];

export function App() {
  countRender("App");
  const [studio] = useState(() => new Studio(createPlayhead(1, 0.01)));
  const [runner] = useState(() => new DatasetRunner(studio));
  const [calibration] = useState(() => new CalibrationRunner());
  const [realRunner] = useState(() => new RealRunner(readText));
  const studioState = useStudio(studio);
  const {
    current,
    failure,
    loading,
    playing,
    example,
    dataset,
    undo,
    redo,
    dirty,
    opened,
    preview: editing,
    project,
    reopenable,
    bank,
    question,
  } = studioState;
  const bankName = bank?.manifest.name ?? null;
  const [initialUi] = useState(() => parseInitialState());
  const [libraryTab, setLibraryTabState] = useState<LibraryTab>(initialUi.libraryTab);
  const setLibraryTab = (t: LibraryTab) => {
    setLibraryTabState(t);
    try {
      localStorage.setItem(LIBRARY_TAB_KEY, t);
    } catch {
      // Storage may be unavailable.
    }
  };
  const [sceneDock, setSceneDock] = useState<SceneDock>(initialUi.sceneDock);
  const [simSource, setSimSource] = useState<SimulateSource>(initialUi.simSource);
  const [importRefreshKey, setImportRefreshKey] = useState(0);
  const [cellDialog, setCellDialog] = useState(false);
  const [projectCheck, setProjectCheck] = useState<CheckResult | null>(null);
  const { playhead } = studio;
  const [mode, setModeState] = useState<Mode>(initialUi.mode);
  const [selection, setSelection] = useState<Scoped<string | null>>({ opened: 0, value: null });
  const [runtime, setRuntime] = useState<FrameTreeRuntime | null>(null);
  const [focusCamera, setFocusCamera] = useState<string | null>(null);
  const [insetOpen, setInsetOpen] = useState(true);
  const [speed, setSpeed] = useState(1);
  const [loop, setLoop] = useState(false);

  const setMode = (m: Mode) => {
    setModeState(m);
    try {
      localStorage.setItem(MODE_KEY, m);
    } catch {
      // Remembering the workspace is a convenience.
    }
  };
  // The cell builder (Scene): while it is open its steps replace the Navigator and the Inspector.
  const cellBuilder = useCellBuilder(studio, studioState, library, () => {
    setLibraryTab("head");
    setMode("library");
  });

  // The selection survives edits (unless they remove it) but not another document.
  const selected =
    selection.opened === opened && selection.value !== null && current?.baked.frames.includes(selection.value)
      ? selection.value
      : selection.opened === opened &&
          selection.value !== null &&
          current?.loaded.scene.robots?.some((r) => r.id === selection.value)
        ? selection.value
        : null;
  const setSelected = useCallback((id: string | null) => setSelection({ opened, value: id }), [opened]);
  // The frame tree's runtime: a new one for every bake.
  const onRuntime = useCallback((r: FrameTreeRuntime) => setRuntime(r), []);
  const robots = current?.baked.robots ?? [];
  const selectedRobot = robots.find((r) => r.id === selected || (selected !== null && selected.startsWith(`${r.id}/`)));
  // Motion is active only when the Scene bottom dock is on the Motion tab.
  const motion = useMotionWorkspace({
    active: mode === "scene" && sceneDock === "motion",
    studio,
    current,
    opened,
    playing,
    playhead,
    runtime,
    selectedRobot: selectedRobot?.id ?? null,
  });
  // World poses with the edit in progress (and any live jogged robot overrides) drawn over the bake.
  const editOverrides = editing?.overrides ?? NO_OVERRIDES;
  // Cameras with physical optics are baked at their entrance pupil; the document places them by
  // their bodies (ADR 0008).
  const bodies = useMemo<Bodies>(() => {
    const out = new Map<string, Iso3>();
    for (const c of current?.loaded.scene.cameras ?? []) {
      const m = c.optics ? current?.session.mechSe3Projection(c.id) : undefined;
      if (m) out.set(c.id, invertIso3(m));
    }
    return out;
  }, [current]);
  const liveJogEnabled = mode === "scene" && sceneDock === "motion";
  const poses = useMemo(
    () =>
      runtime
        ? posed(
            runtime,
            editOverrides,
            bodies,
            liveJogEnabled ? () => motion.jogStore.get()?.overrides ?? NO_OVERRIDES : undefined,
          )
        : null,
    [runtime, editOverrides, bodies, liveJogEnabled, motion.jogStore],
  );
  // What an editor shows and moves: bodies, not projection frames.
  const bodyPose = useMemo(() => (poses ? bodyPoses(poses, bodies) : null), [poses, bodies]);

  usePlaybackClock({ playhead, playing, speed, loop, onEnd: () => studio.setPlaying(false) });

  useEffect(() => {
    studio.start(initialExample());
  }, [studio]);
  useEffect(() => () => studio.dispose(), [studio]);

  useUnsavedGuard(studio);

  // Undo, redo and save act only where the cell is shown.
  const sceneShown = SCENE_MODES.includes(mode);
  useEditShortcuts(studio, sceneShown);

  const markers = useMemo<PlaybackMarker[]>(
    () =>
      current?.baked.samples.flatMap((s, index) => (s.capture ? [{ index, label: `capture ${s.capture.id}` }] : [])) ??
      [],
    [current],
  );

  const scene = current?.loaded.scene;
  const cameras = scene?.cameras ?? [];
  const { shownRobot } = motion;
  // The generated image of a camera at sample `k`, if `k` is a capture it rendered.
  const renderedAt = useCallback(
    (camera: string, k: number): string | null => {
      const capture = current?.baked.samples[k]?.capture?.id;
      if (!dataset?.render?.cameras.includes(camera) || capture === undefined) return null;
      // Per run: a regenerated image has the same path, and the webview would show the cached one.
      return `${fileUrl(`${dataset.output}/images/${camera}/${capture}.png`)}?run=${dataset.run}`;
    },
    [current, dataset],
  );
  // The unified Simulate workspace (Active 3D Scene & Real Dataset / Replay + Desktop Imports).
  const simulate = useSimulateWorkspace({
    active: mode === "simulate",
    source: simSource,
    onSource: setSimSource,
    calibrateArgs: {
      studio,
      current,
      dataset,
      project,
      bank,
      example,
      runner,
      calibration,
      runtime,
      poses,
      playhead,
      renderedAt,
    },
    realRunner,
    onOpenScenePath: (path) => {
      studio.openPaths([path]);
      setMode("scene");
    },
    importRefreshKey,
  });
  const { estimate } = simulate;

  const importPoses = (path: string) => {
    const ids = scene?.robots?.map((r) => r.id) ?? [];
    const robot = ids.length === 1 ? ids[0] : selectedRobot?.id;
    if (!robot) {
      toast({
        title: ids.length === 0 ? "The scene has no robot to move" : "Select the robot that moves",
        tone: "error",
      });
      return;
    }
    void scenarioFromPoses(path, robot)
      .then((scenario) => studio.setScenario(scenario, `import poses ${path.split(/[\\/]/).at(-1) ?? path}`))
      .catch((e: unknown) =>
        toast({
          title: "Could not import the poses",
          description: e instanceof Error ? e.message : String(e),
          tone: "error",
        }),
      );
  };

  const exports = useMemo(() => exportsOf(current, shownRobot), [current, shownRobot]);
  // The desktop app's `etendue export` and `etendue project check` (absent in a browser).
  const native = isTauri();
  const onExportFolder = useMemo(
    () => (native && current?.loaded.scenario ? () => void exportMotionToFolder(current, shownRobot) : null),
    [native, current, shownRobot],
  );
  const projectDir = native && project ? (project.source.absolute?.(project.root) ?? null) : null;
  const onCheckProject = useMemo(
    () =>
      projectDir !== null ? () => void runProjectCheck(projectDir.replace(/\/+$/, "")).then(setProjectCheck) : null,
    [projectDir],
  );
  // The Scene workspace (frame tree, Inspector, gizmo).
  const setup = useSetupWorkspace({
    active: mode === "scene" && sceneDock !== "motion",
    studio,
    current,
    editing,
    project,
    failure,
    selected,
    onSelect: setSelected,
    cellBuilder,
    poses: mode === "scene" && sceneDock !== "motion" ? bodyPose : null,
    playhead,
  });
  const gizmo = mode === "scene" ? (motion.gizmo ?? setup.gizmo) : null;

  const viewportCurrent = mode === "simulate" && simulate.source === "real" ? simulate.realPreview : current;
  const viewport = viewportCurrent ? (
    <Viewport
      current={viewportCurrent}
      playhead={playhead}
      selected={selected}
      onSelect={setSelected}
      onRuntime={onRuntime}
      candidates={motion.candidates}
      overrides={mode === "simulate" && simulate.source === "real" ? NO_OVERRIDES : editOverrides}
      jogStore={liveJogEnabled ? motion.jogStore : undefined}
      bodies={bodies}
      poses={mode === "simulate" && simulate.source === "real" ? null : bodyPose}
      gizmo={gizmo}
      paths={mode === "scene" && sceneDock === "motion" ? motion.paths : undefined}
      estimate={estimate}
    />
  ) : null;

  const isImagesDock = mode === "scene" && sceneDock === "images";
  const isMotionDock = mode === "scene" && sceneDock === "motion";

  const sceneMain = current ? (
    <div className={mode === "simulate" ? "flex h-full min-h-0 flex-col" : "relative flex h-full min-h-0 flex-col"}>
      {mode === "simulate" && simulate.toolbar}
      {mode === "simulate" ? (
        simulate.source === "synthetic" ? (
          <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,2fr)_minmax(0,3fr)] grid-rows-[minmax(0,3fr)_minmax(0,2fr)]">
            {simulate.right}
            <div
              className="relative min-h-0 min-w-0"
              data-testid="viewport"
              data-estimate={estimate ? estimate.cameras.length : undefined}
            >
              {viewport}
              {loading && <div className="absolute top-2 left-2 text-xs text-fg-muted">Loading…</div>}
            </div>
            {simulate.main}
          </div>
        ) : simulate.showViewport && viewport ? (
          <div className="relative min-h-0 flex-1" data-testid="viewport">
            {viewport}
          </div>
        ) : (
          <div className="min-h-0 flex-1">{simulate.main}</div>
        )
      ) : (
        <>
          {isImagesDock && (
            <div className="min-h-0 flex-1">
              <CameraGrid
                session={current.session}
                runtime={runtime}
                poses={poses}
                cameras={cameras}
                targets={scene?.targets ?? []}
                lasers={scene?.lasers ?? []}
                playhead={playhead}
                renderedAt={renderedAt}
                focus={focusCamera}
                onFocus={setFocusCamera}
              />
            </div>
          )}
          <div
            className={
              isImagesDock
                ? insetOpen
                  ? "absolute right-3 bottom-3 z-10 h-52 w-72 overflow-hidden rounded-md border border-line-strong bg-canvas shadow-lg"
                  : "hidden"
                : "relative min-h-0 flex-1"
            }
            data-testid="viewport"
          >
            {viewport}
            {loading && <div className="absolute top-2 left-2 text-xs text-fg-muted">Loading…</div>}
            {isImagesDock && (
              <Button
                variant="ghost"
                size="sm"
                className="absolute top-1 right-1"
                icon={<Minimize2 className="size-3.5" />}
                aria-label="Hide the 3D view"
                onClick={() => setInsetOpen(false)}
              />
            )}
          </div>
          {isImagesDock && !insetOpen && (
            <Button
              size="sm"
              className="absolute right-3 bottom-3 z-10 shadow-lg"
              icon={<Box className="size-4" />}
              onClick={() => setInsetOpen(true)}
            >
              3D view
            </Button>
          )}
          {isMotionDock && motion.chart}
        </>
      )}
    </div>
  ) : mode === "simulate" && simulate.source === "real" ? (
    <div className="flex h-full min-h-0 flex-col">
      {simulate.toolbar}
      <div className="min-h-0 flex-1">{simulate.main}</div>
    </div>
  ) : (
    <div className="grid h-full place-items-center p-6">
      {failure ? (
        <KernelError failure={failure} />
      ) : (
        <Empty>{loading ? "Loading…" : "Open an example from the File menu, or drop a scene.json."}</Empty>
      )}
    </div>
  );

  // Library sub-designers & quick Add-to-Scene placement.
  const placeParent = selected !== null && current?.baked.frames.includes(selected) ? selected : "world";
  const onPlaced = (id: string) => {
    setMode("scene");
    setSelected(id);
  };
  const optics = useOpticsWorkspace({
    studio,
    project,
    current,
    loading,
    parent: placeParent,
    onPlaced,
    active: mode === "library" && libraryTab === "head",
  });
  const rigs = useRigsWorkspace({
    studio,
    project,
    current,
    loading,
    parent: placeParent,
    onPlaced,
    active: mode === "library" && libraryTab === "rig",
  });

  const addComponentToScene = (item: LibraryItem) => {
    let addedId = "";
    const ok = studio.edit(`add ${item.name}`, (d) => {
      if (item.camera) {
        const entity = newEntity(d.scene, "cameras", placeParent, { camera: item });
        addedId = entity.id;
        return { ...d, scene: addEntity(d.scene, "cameras", entity) };
      }
      if (item.target) {
        const entity = newEntity(d.scene, "targets", placeParent, { target: item });
        addedId = entity.id;
        return { ...d, scene: addEntity(d.scene, "targets", entity) };
      }
      if (item.head) {
        const params = headFromItem(item, project);
        if (!params) return d;
        const camId = uniqueId(d.scene, item.id || "cam");
        const laserId = uniqueId(d.scene, "laser");
        const placed = headPlacement(params, placeParent, IDENTITY, camId, laserId);
        addedId = camId;
        let next = addEntity(d.scene, "cameras", placed.camera);
        next = addEntity(next, "lasers", placed.laser);
        return { ...d, scene: next };
      }
      if (item.rig) {
        const rigId = uniqueId(d.scene, item.id || "rig");
        addedId = rigId;
        const expanded = expandRig(item.rig.layout, rigId);
        const withRig = addEntity(d.scene, "rigs", { id: rigId, parent: placeParent, parent_se3_self: IDENTITY });
        return { ...d, scene: applyLayout(withRig, rigId, item.rig.layout, expanded) };
      }
      return d;
    });
    if (ok && addedId) {
      setMode("scene");
      setSelected(addedId);
    }
  };

  const addStationToScene = (kind: "indirect_station" | "light_table") => {
    let addedId = "";
    const ok = studio.edit(`add ${kind}`, (d) => {
      const entity = kind === "indirect_station" ? newIndirectStation(d.scene) : newLightTable(d.scene);
      addedId = entity.id;
      return { ...d, scene: addEntity(d.scene, "lights", entity) };
    });
    if (ok && addedId) {
      setMode("scene");
      setSelected(addedId);
    }
  };

  const libraryActions = useMemo(
    () => ({
      onOpenDesigner: (kind: "head" | "rig") => setLibraryTab(kind),
      onAddToScene: addComponentToScene,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `studio` and `setSelected`/`setMode` are stable; only called in library actions
    [placeParent],
  );
  const libraryPanels = useLibraryWorkspace(studio, studioState, libraryActions, mode === "library");

  const librarySubBar = (
    <div
      className="flex shrink-0 items-center gap-3 border-b border-line bg-surface px-3 py-1.5"
      data-testid="library-tabs"
    >
      <SegmentedControl
        aria-label="Library view"
        size="sm"
        value={libraryTab}
        options={[
          { value: "components", label: "Components" },
          { value: "head", label: "Head Designer" },
          { value: "rig", label: "Rig Designer" },
          { value: "stations", label: "Stations & Robots" },
        ]}
        onValueChange={(v) =>
          (v === "components" || v === "head" || v === "rig" || v === "stations") && setLibraryTab(v)
        }
      />
    </div>
  );

  const libraryLeft =
    libraryTab === "components"
      ? libraryPanels.list
      : libraryTab === "head"
        ? optics.left
        : libraryTab === "rig"
          ? rigs.left
          : null;

  const libraryMain = (
    <div className="flex h-full min-h-0 flex-col">
      {librarySubBar}
      <div className="min-h-0 flex-1 overflow-auto">
        {libraryTab === "components" ? (
          libraryPanels.detail
        ) : libraryTab === "head" ? (
          optics.main
        ) : libraryTab === "rig" ? (
          rigs.main
        ) : (
          <div className="space-y-4">
            <StationPresetsPanel canAddToScene={current !== null} onAddStation={addStationToScene} />
          </div>
        )}
      </div>
    </div>
  );

  const libraryRight =
    libraryTab === "components"
      ? libraryPanels.layers
      : libraryTab === "head"
        ? optics.right
        : libraryTab === "rig"
          ? rigs.right
          : null;

  const sceneRight = isMotionDock ? motion.right : setup.right;
  const left = mode === "library" ? libraryLeft : mode === "scene" ? setup.left : simulate.left;
  const main = mode === "library" ? libraryMain : sceneMain;
  const right =
    mode === "library"
      ? libraryRight
      : mode === "scene"
        ? sceneRight
        : simulate.source === "real"
          ? simulate.right
          : null;

  const handleHeaderImport = native
    ? () =>
        void pickAnyImport("Import calibration dataset, export, or scene", false).then((picked) => {
          if (!picked) return;
          setImportRefreshKey((n) => n + 1);
          if (picked.kind === "scene") {
            studio.openPaths([picked.path]);
            setMode("scene");
          } else {
            simulate.importItem(picked);
            setMode("simulate");
          }
        })
    : null;

  // A pane that fails to render shows why, and starts again in another workspace or document.
  const guarded = (pane: ReactNode) => (
    <ErrorBoundary area="This pane" resetKey={`${mode}/${libraryTab}/${sceneDock}/${simSource}/${opened}`}>
      {pane}
    </ErrorBoundary>
  );

  const header = useMemo(
    () => (
      <Header
        label={current?.loaded.label ?? null}
        description={current?.loaded.scene.description ?? null}
        dirty={dirty}
        mode={mode}
        modes={MODES}
        onMode={setMode}
        undo={sceneShown ? undo : null}
        redo={sceneShown ? redo : null}
        onUndo={studio.undo}
        onRedo={studio.redo}
        example={example}
        project={project ? { name: project.manifest.name, writable: project.write !== null } : null}
        cells={project?.cells ?? NO_CELLS}
        onExample={studio.openExample}
        onProject={studio.canOpenProjects() ? (create) => void studio.openProject(create) : null}
        reopenable={reopenable}
        onReopen={() => void studio.reopenProject()}
        bank={bankName}
        onBank={!isTauri() && studio.canOpenProjects() ? () => void studio.chooseBank() : null}
        onSaveAsCell={current && project?.write ? () => setCellDialog(true) : null}
        onFiles={studio.openFiles}
        onPaths={studio.openPaths}
        onImport={handleHeaderImport}
        onPoses={current ? importPoses : null}
        onSave={current ? (as) => void studio.save(as) : null}
        exports={exports}
        onExportFolder={onExportFolder}
        onCheckProject={onCheckProject}
      />
    ),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `setMode`, `importPoses`, `handleHeaderImport` only depend on stable state/mode
    [
      current,
      dirty,
      mode,
      sceneShown,
      undo,
      redo,
      studio,
      example,
      project,
      reopenable,
      bankName,
      exports,
      onExportFolder,
      onCheckProject,
      native,
    ],
  );

  return (
    <>
      <AppShell
        storageKey="etendue-studio"
        header={header}
        left={guarded(left)}
        leftLabel={
          mode === "library"
            ? libraryTab === "components"
              ? "Library items"
              : "Design"
            : mode === "simulate"
              ? "Datasets"
              : "Scene frames"
        }
        main={guarded(main)}
        right={guarded(right)}
        rightLabel={
          mode === "library"
            ? libraryTab === "components"
              ? "Layers"
              : "Figures"
            : isMotionDock
              ? "Program"
              : mode === "simulate"
                ? "Results"
                : "Inspector"
        }
        rightSize={{ defaultSize: 380, minSize: 260, maxSize: "50%" }}
        bottom={
          mode !== "library" &&
          viewportCurrent &&
          (mode === "scene" || simulate.source === "synthetic" || simulate.showViewport) && (
            <div className="flex items-center border-t border-line bg-surface">
              <div className="min-w-0 flex-1">
                <PlaybackBar
                  playhead={playhead}
                  playing={playing}
                  onPlayingChange={studio.setPlaying}
                  speed={speed}
                  onSpeedChange={setSpeed}
                  loop={loop}
                  onLoopChange={setLoop}
                  markers={markers}
                />
              </div>
              {mode === "scene" && (
                <div className="flex shrink-0 items-center gap-1 pr-2">
                  <Button
                    size="sm"
                    variant={isImagesDock ? "primary" : "ghost"}
                    icon={<Camera className="size-3.5" />}
                    onClick={() => setSceneDock((d) => (d === "images" ? "none" : "images"))}
                  >
                    Camera Views
                  </Button>
                  <Button
                    size="sm"
                    variant={isMotionDock ? "primary" : "ghost"}
                    icon={<Activity className="size-3.5" />}
                    onClick={() => setSceneDock((d) => (d === "motion" ? "none" : "motion"))}
                  >
                    Motion
                  </Button>
                </div>
              )}
            </div>
          )
        }
      />
      {libraryPanels.dialogs}
      {project && (
        <CellDialog
          open={cellDialog}
          onOpenChange={setCellDialog}
          project={project.manifest.name}
          taken={project.manifest.cells ?? []}
          onSave={studio.saveAsCell}
        />
      )}
      <ProjectCheckDialog result={projectCheck} onClose={() => setProjectCheck(null)} />
      {setup.dialog}
      <ConfirmDialog
        open={question !== null}
        onOpenChange={(open) => !open && studio.answer(false)}
        title={question?.title ?? ""}
        description={question?.description ?? ""}
        confirmLabel={question?.confirmLabel ?? "OK"}
        destructive
        onConfirm={() => studio.answer(true)}
      />
      <Toaster />
    </>
  );
}
