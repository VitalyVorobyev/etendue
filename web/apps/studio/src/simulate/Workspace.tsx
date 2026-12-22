/**
 * What Cell and Evaluate show of the open cell's cameras, and Evaluate's other source, a real
 * dataset. In Cell (`scope: "cell"`) that is the camera wall and the controls of its image; in
 * Evaluate the dataset, its calibration and the results: it guides the user cleanly from source selection (Active 3D Scene
 * or Imported Real Dataset) through Generation / Cell Lighting -> Calibration Twin / Replay ->
 * Visual Results & Live 3D Rig Preview.
 */

import { Badge, Button, SegmentedControl } from "@vitavision/ui";
import { Box, CheckCircle2, FileUp, Layers } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";

import { useCalibrateWorkspace } from "../calibrate/Workspace";
import { isTauri } from "../io/tauri";
import { type Baked, bakedFromPreview } from "../kernel/etendue";
import { type ImportedItem, realScenePreview } from "../kernel/real";
import { useRealRun } from "../state/realRun";
import { useRealWorkspace } from "../real/Workspace";
import { countRender } from "../state/renders";
import type { PanelScope } from "./SimulatePanel";
import { ImportDrawer, useImportedList } from "./ImportDrawer";

export type SimulateSource = "synthetic" | "real";

export interface SimulateWorkspace {
  /** Top guided bar (Source switch + Quick Import + 3D preview toggle). */
  toolbar: ReactNode;
  /** Left panel for real datasets + imports (when source === "real"); none on the open cell. */
  left: ReactNode;
  /** Primary content area (`calibrate.observations` or `real.main`). */
  main: ReactNode;
  /** Right panel: the one controls panel on the open cell (`calibrate.panel`), or `real.right`. */
  right: ReactNode;
  /** Estimate drawing over the active 3D scene in synthetic calibration mode. */
  estimate: ReturnType<typeof useCalibrateWorkspace>["estimate"];
  /** Live 3D workcell preview for the active real run/replay, if loaded. */
  realPreview: Baked | null;
  /** Active source mode and whether the 3D Viewport should show instead of 2D images/charts. */
  showViewport: boolean;
  source: SimulateSource;
  setSource: (s: SimulateSource) => void;
  importItem: (item: ImportedItem) => void;
}

type CalibrateArgs = Omit<Parameters<typeof useCalibrateWorkspace>[0], "active" | "scope">;

export function useSimulateWorkspace({
  active,
  scope,
  source,
  onSource,
  calibrateArgs,
  realRunner,
  onOpenScenePath,
  importRefreshKey = 0,
  toolbarExtra,
}: {
  active: boolean;
  /** Cell shows only the open cell (`source` "synthetic"). */
  scope: PanelScope;
  source: SimulateSource;
  onSource: (s: SimulateSource) => void;
  calibrateArgs: CalibrateArgs;
  realRunner: Parameters<typeof useRealWorkspace>[0];
  onOpenScenePath: (path: string) => void;
  importRefreshKey?: number;
  /** More controls at the end of the bar on the open cell (the layout's). */
  toolbarExtra?: ReactNode;
}): SimulateWorkspace {
  countRender("SimulateWorkspace");
  const native = isTauri();
  const realState = useRealRun(realRunner);
  const [preferViewport, setPreferViewport] = useState(false);
  const [preview, setPreview] = useState<{ key: string; baked: Baked } | null>(null);
  const lastPreviewRef = useRef<Baked | null>(null);

  const calibrate = useCalibrateWorkspace({
    ...calibrateArgs,
    active: active && source === "synthetic",
    scope,
  });

  const real = useRealWorkspace(realRunner, calibrateArgs.project, active && source === "real");

  // Resolve which run/replay path to preview in 3D when in real mode.
  const activeRunPath = realState.calibrated?.run ?? null;
  useEffect(() => {
    if (!active || source !== "real" || !native || !activeRunPath) {
      return;
    }
    let alive = true;
    void realScenePreview(activeRunPath)
      .then((res) => {
        if (!alive) return;
        const baked = bakedFromPreview(res.label, res.scene, res.baked);
        lastPreviewRef.current?.session.free();
        lastPreviewRef.current = baked;
        setPreview({ key: activeRunPath, baked });
      })
      .catch(() => {
        // Real preview is opportunistic (e.g. mocked test shell without native command).
      });
    return () => {
      alive = false;
    };
  }, [active, source, native, activeRunPath]);

  useEffect(() => {
    return () => {
      lastPreviewRef.current?.session.free();
      lastPreviewRef.current = null;
    };
  }, []);

  const imports = useImportedList(importRefreshKey);

  const handleOpenItem = (item: ImportedItem) => {
    if (item.kind === "scene") {
      onOpenScenePath(item.path);
      return;
    }
    onSource("real");
    if (native && !realState.running) {
      const trials = 20;
      const seed = 0;
      void realRunner.start({
        dataset: item.kind === "calibration_export" ? item.name : item.path,
        exportPath: item.export_path ?? null,
        trials,
        seed,
      });
    }
  };

  if (!active) {
    return {
      toolbar: null,
      left: null,
      main: null,
      right: null,
      estimate: null,
      realPreview: null,
      showViewport: false,
      source,
      setSource: onSource,
      importItem: handleOpenItem,
    };
  }

  const hasSyntheticDataset = calibrateArgs.dataset !== null;
  const activeRealPreview = preview?.key === activeRunPath ? preview.baked : null;

  const toolbar = (
    <div
      className="flex shrink-0 flex-wrap items-center gap-3 border-b border-line bg-surface px-3 py-2 text-xs"
      data-testid="evaluate-bar"
    >
      <SegmentedControl
        aria-label="What to evaluate"
        size="sm"
        value={source}
        options={[
          { value: "synthetic", label: "This cell" },
          { value: "real", label: "Real data" },
        ]}
        onValueChange={(v) => (v === "synthetic" || v === "real") && onSource(v)}
      />

      {source === "synthetic" ? (
        <div className="flex items-center gap-2 text-fg-muted">
          {hasSyntheticDataset ? (
            <Badge tone="normal">
              <span className="inline-flex items-center gap-1">
                <CheckCircle2 className="size-3.5 text-signal" />
                Dataset ready
              </span>
            </Badge>
          ) : (
            <span>Generate a dataset of the open cell and calibrate it in the controls panel</span>
          )}
        </div>
      ) : (
        <div className="flex items-center gap-2 text-fg-muted">
          {native && (
            <>
              <Button
                size="sm"
                variant="ghost"
                icon={<FileUp className="size-3.5" />}
                onClick={() => void imports.pickFile(handleOpenItem)}
              >
                Import…
              </Button>
              {activeRealPreview && (
                <Button
                  size="sm"
                  variant={preferViewport ? "primary" : "ghost"}
                  icon={<Box className="size-3.5" />}
                  onClick={() => setPreferViewport((v) => !v)}
                >
                  {preferViewport ? "Show Reports / Images" : "Preview 3D Rig"}
                </Button>
              )}
            </>
          )}
        </div>
      )}

      {source === "synthetic" && native && (
        <Button
          size="sm"
          variant="ghost"
          className="ml-auto"
          icon={<Layers className="size-3.5" />}
          onClick={() => void imports.pickFile(handleOpenItem)}
        >
          Import…
        </Button>
      )}
      {source === "synthetic" && toolbarExtra && <div className={native ? "" : "ml-auto"}>{toolbarExtra}</div>}
    </div>
  );

  const realLeft = (
    <div className="flex h-full min-h-0 flex-col">
      <ImportDrawer
        items={imports.items}
        error={imports.error}
        onPickFile={() => void imports.pickFile(handleOpenItem)}
        onPickFolder={() => void imports.pickFolder(handleOpenItem)}
        onOpenItem={handleOpenItem}
        onRemoveItem={(p) => void imports.remove(p)}
      />
      <div className="min-h-0 flex-1 overflow-auto">{real.left}</div>
    </div>
  );

  const showViewport = source === "synthetic" || (preferViewport && activeRealPreview !== null);

  return {
    toolbar,
    left: source === "real" ? realLeft : null,
    main: source === "synthetic" ? calibrate.observations : real.main,
    right: source === "synthetic" ? calibrate.panel : real.right,
    estimate: source === "synthetic" ? calibrate.estimate : null,
    realPreview: source === "real" ? activeRealPreview : null,
    showViewport,
    source,
    setSource: onSource,
    importItem: handleOpenItem,
  };
}
