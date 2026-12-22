import { type FrameTreeRuntime, type Iso3, invertIso3 } from "@vitavision/three";
import { ConfirmDialog, Empty } from "@vitavision/ui";
import {
  AppShell,
  NavRail,
  NavRailItem,
  type PlaybackMarker,
  StatusBar,
  Toaster,
  createPlayhead,
} from "@vitavision/workbench";
import { Blocks, Box, ClipboardCheck, FolderKanban, Lightbulb } from "lucide-react";
import { type ReactNode, useCallback, useEffect, useMemo, useState } from "react";
import library from "virtual:etendue-robots";

import type { TargetSpec } from "@etendue/wasm";
import type { Cell } from "./io/project";
import { targetKind } from "./io/targetKind";
import { isTauri } from "./io/tauri";
import { type Bodies, type PoseOverride, bodyPoses, posed } from "./kernel/posed";
import { pickAnyImport, readText } from "./kernel/real";
import { useLibraryPane } from "./library/LibraryPane";
import { useMotionWorkspace } from "./motion/Workspace";
import { importPoses as importPosesInto } from "./scene/place";
import { useSetupWorkspace } from "./setup/Workspace";
import { CellSide } from "./shell/CellSide";
import { PlaybackDock } from "./shell/PlaybackDock";
import { Footprints } from "./simulate/glare/Footprints";
import { SimLayoutControls, SimulateSplit, useSimLayout } from "./simulate/SimulateSplit";
import { PANEL_SIZE } from "./simulate/SimulatePanel";
import { type SimulateSource, useSimulateWorkspace } from "./simulate/Workspace";
import { useCellBuilder } from "./cell/CellBuilder";
import { LightWorkspace } from "./light/LightWorkspace";
import { lightAvailable } from "./light/store";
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
import {
  type CellDock,
  type CellTab,
  type LibraryTab,
  parseInitialState,
  rememberLibraryTab,
  rememberMode,
} from "./state/uiPrefs";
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
  cell: <Box className="size-4" />,
  evaluate: <ClipboardCheck className="size-4" />,
  light: <Lightbulb className="size-4" />,
};

/** The workspaces where Undo, Redo and Save act on the open cell. */
const SCENE_MODES: readonly Mode[] = ["cell", "evaluate"];

/** A target in a few words: its kind, and the reader that shows it if it has one. */
function targetLabel(target: TargetSpec): string {
  const kind = targetKind(target);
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
  const [dock, setDock] = useState<CellDock>(initialUi.dock);
  const [cellTab, setCellTab] = useState<CellTab>("element");
  const [simSource, setSimSource] = useState<SimulateSource>(initialUi.source);
  const [evaluateLayout, setEvaluateLayout] = useSimLayout("evaluate");
  const [cellLayout, setCellLayout] = useSimLayout("cell");
  const [importRefreshKey, setImportRefreshKey] = useState(0);
  const [cellDialog, setCellDialog] = useState(false);
  const [projectCheck, setProjectCheck] = useState<CheckResult | null>(null);
  const { playhead } = studio;
  const [mode, setModeState] = useState<Mode>(initialUi.mode);
  const [selection, setSelection] = useState<Scoped<string | null>>({ opened: 0, value: null });
  const [runtime, setRuntime] = useState<FrameTreeRuntime | null>(null);
  const inCell = mode === "cell";
  const inMotion = inCell && dock === "motion";
  const evaluating = mode === "evaluate";

  const setMode = (m: Mode) => {
    setModeState(m);
    rememberMode(m);
  };
  // The cell builder (Cell): while it is open its steps replace the Navigator and the Inspector.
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
  const setSelected = useCallback(
    (id: string | null) => {
      setSelection({ opened, value: id });
      // What was just picked is what to look at.
      if (id !== null) setCellTab("element");
    },
    [opened],
  );
  // The frame tree's runtime: a new one for every bake.
  const onRuntime = useCallback((r: FrameTreeRuntime) => setRuntime(r), []);
  const robots = current?.baked.robots ?? [];
  const selectedRobot = robots.find((r) => r.id === selected || (selected !== null && selected.startsWith(`${r.id}/`)));
  const motion = useMotionWorkspace({
    active: inMotion,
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
  const poses = useMemo(
    () =>
      runtime
        ? posed(
            runtime,
            editOverrides,
            bodies,
            inMotion ? () => motion.jogStore.get()?.overrides ?? NO_OVERRIDES : undefined,
          )
        : null,
    [runtime, editOverrides, bodies, inMotion, motion.jogStore],
  );
  // What an editor shows and moves: bodies, not projection frames.
  const bodyPose = useMemo(() => (poses ? bodyPoses(poses, bodies) : null), [poses, bodies]);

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
  // The cameras' images: of the open cell (Cell, Evaluate), or a real dataset (Evaluate).
  const simulate = useSimulateWorkspace({
    active: inCell || evaluating,
    scope: inCell ? "cell" : "evaluate",
    source: inCell ? "synthetic" : simSource,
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
      setMode("cell");
    },
    importRefreshKey,
    toolbarExtra: <SimLayoutControls layout={evaluateLayout} onLayout={setEvaluateLayout} />,
  });
  const { estimate } = simulate;
  // Evaluate on the open cell: its 3-D view and camera wall, with the controls panel foldable.
  const simulating = evaluating && simulate.source === "synthetic";
  const real = evaluating && simulate.source === "real";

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
            void studio.openProjectAt(picked.path).then(() => setMode("cell"));
          } else if (picked.kind === "scene") {
            studio.openPaths([picked.path]);
            setMode("cell");
          } else {
            simulate.importItem(picked);
            setMode("evaluate");
          }
        });
      }
    : undefined;

  const setupActions = useMemo(
    () => ({
      onOpenCameras: () => setCellLayout({ wall: true }),
      onOpenMotion: () => setDock("motion"),
      onRunSimulation: () => setMode("evaluate"),
      onOpenLibrary: () => {
        setLibraryTab("components");
        setMode("library");
      },
      onImport: handleHeaderImport,
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- navigation helpers wrap stable setters
    [native],
  );

  // The Cell workspace's tree, Inspector and handle.
  const setup = useSetupWorkspace({
    active: inCell && !inMotion,
    studio,
    current,
    editing,
    project,
    failure,
    selected,
    onSelect: setSelected,
    cellBuilder,
    poses: inCell && !inMotion ? bodyPose : null,
    playhead,
    actions: setupActions,
  });
  const gizmo = inCell ? (motion.gizmo ?? setup.gizmo) : null;

  const viewportCurrent = real ? simulate.realPreview : current;
  const viewport = viewportCurrent ? (
    <Viewport
      current={viewportCurrent}
      playhead={playhead}
      selected={selected}
      onSelect={setSelected}
      onRuntime={onRuntime}
      candidates={motion.candidates}
      overrides={real ? NO_OVERRIDES : editOverrides}
      jogStore={inMotion ? motion.jogStore : undefined}
      bodies={bodies}
      poses={real ? null : bodyPose}
      gizmo={gizmo}
      paths={inMotion ? motion.paths : undefined}
      estimate={estimate}
    >
      <Footprints />
    </Viewport>
  ) : null;

  const split = current && (inCell || simulating) && (
    <SimulateSplit
      owner={inCell ? "cell" : "evaluate"}
      // The Motion dock takes the cameras' place: its chart goes under the 3-D view.
      layout={inCell ? (inMotion ? { ...cellLayout, view3d: true, wall: false } : cellLayout) : evaluateLayout}
      viewport={viewport}
      current={current}
      poses={poses}
      playhead={playhead}
      estimate={estimate}
      loading={loading}
      wall={simulate.main}
    />
  );
  const cellMain = real ? (
    <div className="flex h-full min-h-0 flex-col">
      {simulate.toolbar}
      {simulate.showViewport && viewport ? (
        <div className="relative min-h-0 flex-1" data-testid="viewport">
          {viewport}
        </div>
      ) : (
        <div className="min-h-0 flex-1">{simulate.main}</div>
      )}
    </div>
  ) : split ? (
    <div className="flex h-full min-h-0 flex-col">
      {evaluating && simulate.toolbar}
      {split}
      {inMotion && motion.chart}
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

  const libraryPane = useLibraryPane({
    active: mode === "library",
    tab: libraryTab,
    onTab: setLibraryTab,
    studio,
    state: studioState,
    selected,
    onPlaced: (id) => {
      setMode("cell");
      setSelected(id);
    },
  });

  const cellRight = inMotion ? (
    motion.right
  ) : cellBuilder.active ? (
    setup.right
  ) : (
    <CellSide tab={cellTab} onTab={setCellTab} element={setup.right} image={simulate.right} />
  );
  const left = mode === "library" ? libraryPane.left : inCell ? setup.left : evaluating ? simulate.left : null;
  const right = mode === "library" ? libraryPane.right : inCell ? cellRight : evaluating ? simulate.right : null;
  const writableProject =
    project?.write && project.source.absolute ? project.source.absolute(project.root).replace(/[\\/]+$/, "") : null;
  const main =
    mode === "projects" ? (
      <ProjectsWorkspace studio={studio} state={studioState} onOpened={() => setMode("cell")} />
    ) : mode === "light" ? (
      <LightWorkspace
        project={writableProject}
        onOpenCell={() => {
          setCellTab("image");
          setMode("cell");
        }}
      />
    ) : mode === "library" ? (
      libraryPane.main
    ) : (
      cellMain
    );

  // A pane that fails to render shows why, and starts again in another workspace or document.
  const guarded = (pane: ReactNode) => (
    <ErrorBoundary area="This pane" resetKey={`${mode}/${libraryTab}/${dock}/${simSource}/${opened}`}>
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
  const playbackShown = viewportCurrent !== null && (inCell || simulating || (real && simulate.showViewport));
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
        leftSize={evaluating ? { defaultSize: 380, minSize: 280, maxSize: "48%" } : undefined}
        leftLabel={mode === "library" ? libraryPane.leftLabel : evaluating ? "Datasets" : "Scene frames"}
        main={guarded(main)}
        right={simulating && (!evaluateLayout.panel || right === null) ? null : guarded(right)}
        rightLabel={
          mode === "library"
            ? libraryPane.rightLabel
            : inMotion
              ? "Program"
              : evaluating
                ? simulating
                  ? "Controls"
                  : "Results"
                : "Inspector"
        }
        rightSize={simulating ? PANEL_SIZE : { defaultSize: 380, minSize: 260, maxSize: "50%" }}
        bottom={
          <div className="flex flex-col">
            <PlaybackDock
              shown={playbackShown}
              studio={studio}
              playhead={playhead}
              playing={playing}
              markers={markers}
              cell={
                inCell
                  ? {
                      cameras: !inMotion && cellLayout.wall,
                      motion: inMotion,
                      onCameras: () => {
                        setDock("none");
                        setCellLayout({ wall: inMotion || !cellLayout.wall });
                      },
                      onMotion: () => setDock(inMotion ? "none" : "motion"),
                      layout: !inMotion && (
                        <SimLayoutControls layout={cellLayout} onLayout={setCellLayout} panel={false} />
                      ),
                    }
                  : null
              }
            />
            {statusBar}
          </div>
        }
      />
      {libraryPane.dialogs}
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
