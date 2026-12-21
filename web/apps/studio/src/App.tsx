import { type FrameTreeRuntime, type Iso3, invertIso3 } from "@vitavision/three";
import { Button, ConfirmDialog, Empty, SegmentedControl } from "@vitavision/ui";
import {
  AppShell,
  NavRail,
  NavRailItem,
  PlaybackBar,
  type PlaybackMarker,
  StatusBar,
  Toaster,
  createPlayhead,
  usePlaybackClock,
} from "@vitavision/workbench";
import { Activity, Blocks, Box, Camera, FolderKanban, Lightbulb, Minimize2, PlaySquare } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import library from "virtual:etendue-robots";

import type { LibraryItem, TargetSpec } from "@etendue/wasm";
import type { Cell } from "./io/project";
import { fileUrl, isTauri } from "./io/tauri";
import { type Bodies, type PoseOverride, bodyPoses, posed } from "./kernel/posed";
import { pickAnyImport, readText } from "./kernel/real";
import { StationPresetsPanel } from "./library/ComponentEditors";
import { useLibraryWorkspace } from "./library/Workspace";
import { useMotionWorkspace } from "./motion/Workspace";
import { useOpticsWorkspace } from "./optics/Workspace";
import { useRigsWorkspace } from "./rigs/Workspace";
import {
  addComponentToScene as addComponent,
  addStationToScene as addStation,
  importPoses as importPosesInto,
} from "./scene/place";
import { useSetupWorkspace } from "./setup/Workspace";
import { Footprints } from "./simulate/glare/Footprints";
import { SimLayoutControls, SimulateSplit, useSimLayout } from "./simulate/SimulateSplit";
import { PANEL_SIZE } from "./simulate/SimulatePanel";
import { type SimulateSource, useSimulateWorkspace } from "./simulate/Workspace";
import { useCellBuilder } from "./cell/CellBuilder";
import { LightWorkspace } from "./light/LightWorkspace";
import { lightAvailable } from "./light/store";
import { CameraGrid } from "./panels/CameraGrid";
import { CellDialog } from "./panels/CellDialog";
import { ErrorBoundary } from "./panels/ErrorBoundary";
import { exportsOf } from "./panels/exports";
import { type CheckResult, ProjectCheckDialog, exportMotionToFolder, runProjectCheck } from "./panels/NativeTools";
import { Header, MODES, type Mode } from "./panels/Header";
import { Viewport } from "./panels/Viewport";
import { ProjectsWorkspace } from "./projects/ProjectsWorkspace";
import { deviceSpec } from "./scene/einkDevices";
import { CalibrationRunner } from "./state/calibrationRun";
import { RealRunner } from "./state/realRun";
import { DatasetRunner } from "./state/datasetRun";
import { useUnsavedGuard } from "./state/guard";
import { useEditShortcuts } from "./state/shortcuts";
import { Studio, initialExample, useStudio } from "./state/studio";
import { type LibraryTab, type SceneDock, parseInitialState, rememberLibraryTab, rememberMode } from "./state/uiPrefs";
import { countRender } from "./state/renders";
import { KernelError } from "./panels/KernelError";

/** A value that belongs to one opened document: it resets when another one opens. */
interface Scoped<T> {
  opened: number;
  value: T;
}

const NO_OVERRIDES: readonly PoseOverride[] = [];
const NO_CELLS: readonly Cell[] = [];

const MODE_ICONS: Record<Mode, ReactNode> = {
  projects: <FolderKanban className="size-4" />,
  library: <Blocks className="size-4" />,
  scene: <Box className="size-4" />,
  simulate: <PlaySquare className="size-4" />,
  light: <Lightbulb className="size-4" />,
};

/** The workspaces where Undo, Redo and Save act on the open cell. */
const SCENE_MODES: readonly Mode[] = ["scene", "simulate"];

/** A target in a few words: its kind, and the reader that shows it if it has one. */
function targetLabel(target: TargetSpec): string {
  const g = target.geometry;
  const kind = g.type === "board" ? g.board.kind : g.type === "printed" ? g.target.kind : "rectangle";
  return target.housing && target.housing !== "plate" ? `${kind} on ${deviceSpec(target.housing).shortLabel}` : kind;
}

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
    rememberLibraryTab(t);
  };
  const [sceneDock, setSceneDock] = useState<SceneDock>(initialUi.sceneDock);
  const [simSource, setSimSource] = useState<SimulateSource>(initialUi.simSource);
  const [simLayout, setSimLayout] = useSimLayout();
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
    rememberMode(m);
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
    },
    realRunner,
    onOpenScenePath: (path) => {
      studio.openPaths([path]);
      setMode("scene");
    },
    importRefreshKey,
    toolbarExtra: <SimLayoutControls layout={simLayout} onLayout={setSimLayout} />,
  });
  const { estimate } = simulate;
  // Simulate on the open cell: its 3-D view and camera wall, with the side panels foldable.
  const simulating = mode === "simulate" && simulate.source === "synthetic";

  const importPoses = (path: string) => importPosesInto(studio, scene, selectedRobot?.id, path);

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
  const handleHeaderImport = native
    ? () => {
        void pickAnyImport("Import calibration dataset, export, or scene", false).then((picked) => {
          if (!picked) return;
          setImportRefreshKey((n) => n + 1);
          if (picked.kind === "project") {
            void studio.openProjectAt(picked.path).then(() => setMode("scene"));
          } else if (picked.kind === "scene") {
            studio.openPaths([picked.path]);
            setMode("scene");
          } else {
            simulate.importItem(picked);
            setMode("simulate");
          }
        });
      }
    : undefined;

  const setupActions = useMemo(
    () => ({
      onOpenCameras: () => setSceneDock("images"),
      onOpenMotion: () => setSceneDock("motion"),
      onRunSimulation: () => setMode("simulate"),
      onOpenLibrary: () => {
        setLibraryTab("components");
        setMode("library");
      },
      onImport: handleHeaderImport,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- navigation helpers wrap stable setters
    [native],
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
    actions: setupActions,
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
    >
      {mode === "simulate" && <Footprints />}
    </Viewport>
  ) : null;

  const isImagesDock = mode === "scene" && sceneDock === "images";
  const isMotionDock = mode === "scene" && sceneDock === "motion";

  const sceneMain = current ? (
    <div className={mode === "simulate" ? "flex h-full min-h-0 flex-col" : "relative flex h-full min-h-0 flex-col"}>
      {mode === "simulate" && simulate.toolbar}
      {mode === "simulate" ? (
        simulate.source === "synthetic" ? (
          <SimulateSplit
            layout={simLayout}
            viewport={viewport}
            current={current}
            poses={poses}
            playhead={playhead}
            estimate={estimate}
            loading={loading}
            wall={simulate.main}
          />
        ) : simulate.showViewport && viewport ? (
          <div className="relative min-h-0 flex-1" data-testid="viewport">
            {viewport}
          </div>
        ) : (
          <div className="min-h-0 flex-1">{simulate.main}</div>
        )
      ) : (
        <div
          className={
            isImagesDock && insetOpen
              ? "grid min-h-0 flex-1 grid-cols-[minmax(0,3fr)_minmax(0,2fr)]"
              : "relative flex min-h-0 flex-1 flex-col"
          }
        >
          {isImagesDock && (
            <div className="min-h-0 min-w-0 flex-1">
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
                  ? "relative min-h-0 min-w-0 border-l border-line"
                  : "hidden"
                : "relative min-h-0 flex-1"
            }
            data-testid="viewport"
          >
            {viewport}
            {loading && <div className="absolute top-2 left-2 text-xs text-fg-muted">Loading…</div>}
            {isImagesDock && insetOpen && (
              <Button
                variant="ghost"
                size="sm"
                className="absolute top-2 left-2 z-10 bg-surface/85"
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
        </div>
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
    const id = addComponent(studio, project, placeParent, item);
    if (id) onPlaced(id);
  };
  const addStationToScene = (kind: "indirect_station" | "light_table") => {
    const id = addStation(studio, kind);
    if (id) onPlaced(id);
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
  const aside = mode !== "projects" && mode !== "light";
  const left = !aside ? null : mode === "library" ? libraryLeft : mode === "scene" ? setup.left : simulate.left;
  const writableProject =
    project?.write && project.source.absolute ? project.source.absolute(project.root).replace(/[\\/]+$/, "") : null;
  const main =
    mode === "projects" ? (
      <ProjectsWorkspace studio={studio} state={studioState} onOpened={() => setMode("scene")} />
    ) : mode === "light" ? (
      <LightWorkspace project={writableProject} onOpenSimulate={() => setMode("simulate")} />
    ) : mode === "library" ? (
      libraryMain
    ) : (
      sceneMain
    );
  const right = !aside ? null : mode === "library" ? libraryRight : mode === "scene" ? sceneRight : simulate.right;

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
        onImport={handleHeaderImport ?? null}
        onPoses={current ? importPoses : null}
        onSave={current ? (as) => void studio.save(as) : null}
        exports={exports}
        onExportFolder={onExportFolder}
        onCheckProject={onCheckProject}
      />
    ),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `importPoses`, `handleHeaderImport` only depend on stable state/mode
    [
      current,
      dirty,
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

  const navRail = (
    <NavRail value={mode} onValueChange={(v) => setMode(v as Mode)}>
      {MODES.filter((m) => m.value !== "light" || lightAvailable()).map((m) => (
        <NavRailItem key={m.value} value={m.value} label={m.label} icon={MODE_ICONS[m.value]} />
      ))}
    </NavRail>
  );
  const playbackShown =
    mode !== "projects" &&
    mode !== "library" &&
    mode !== "light" &&
    viewportCurrent !== null &&
    (mode === "scene" || simulate.source === "synthetic" || simulate.showViewport);
  const firstTarget = scene?.targets?.[0];
  const statusBar = (
    <StatusBar
      start={[
        { label: "Project", value: project?.manifest.name ?? null },
        { label: "Target", value: firstTarget ? targetLabel(firstTarget) : null },
        {
          label: "Cell",
          value: scene
            ? `${cameras.length} cameras, ${(scene.lasers ?? []).length} lasers, ${(scene.lights ?? []).length} lights`
            : null,
        },
      ]}
    />
  );

  return (
    <>
      <AppShell
        storageKey={simulating ? "etendue-studio:simulate" : "etendue-studio"}
        header={header}
        rail={navRail}
        left={simulating ? null : guarded(left)}
        leftSize={mode === "simulate" ? { defaultSize: 380, minSize: 280, maxSize: "48%" } : undefined}
        leftLabel={
          mode === "library"
            ? libraryTab === "components"
              ? "Library items"
              : "Design"
            : mode === "simulate"
              ? simulate.source === "synthetic"
                ? "Simulate"
                : "Datasets"
              : "Scene frames"
        }
        main={guarded(main)}
        right={simulating && (!simLayout.panel || right === null) ? null : guarded(right)}
        rightLabel={
          mode === "library"
            ? libraryTab === "components"
              ? "Layers"
              : "Figures"
            : isMotionDock
              ? "Program"
              : mode === "simulate"
                ? simulating
                  ? "Controls"
                  : "Results"
                : "Inspector"
        }
        rightSize={simulating ? PANEL_SIZE : { defaultSize: 380, minSize: 260, maxSize: "50%" }}
        bottom={
          <div className="flex flex-col">
            {playbackShown && (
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
            )}
            {statusBar}
          </div>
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
