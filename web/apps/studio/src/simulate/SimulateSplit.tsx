import { Button } from "@vitavision/ui";
import { type Playhead, SplitPane } from "@vitavision/workbench";
import { Box, Columns2, PanelRight, Rows2 } from "lucide-react";
import { type ReactNode, useCallback, useState } from "react";

import type { Baked } from "../kernel/etendue";
import type { PoseSource } from "../kernel/posed";
import { LaserHexagon } from "./LaserHexagon";
import { type LayoutOwner, type SimLayout, loadLayout, saveLayout } from "./wallLayout";

/** A workspace's layout, remembered across reloads. */
export function useSimLayout(owner: LayoutOwner): [SimLayout, (patch: Partial<SimLayout>) => void] {
  const [layout, setLayout] = useState<SimLayout>(() => loadLayout(owner));
  const update = useCallback(
    (patch: Partial<SimLayout>) => {
      setLayout((l) => {
        const next = { ...l, ...patch };
        // One of the two always shows.
        if (!next.view3d && !next.wall) {
          if (patch.wall === false) next.view3d = true;
          else next.wall = true;
        }
        saveLayout(owner, next);
        return next;
      });
    },
    [owner],
  );
  return [layout, update];
}

/** Hide the 3-D view, turn the split, and (Evaluate) fold the controls panel away. */
export function SimLayoutControls({
  layout,
  onLayout,
  panel = true,
}: {
  layout: SimLayout;
  onLayout: (patch: Partial<SimLayout>) => void;
  /** Whether the controls panel folds away here. */
  panel?: boolean;
}) {
  const vertical = layout.orientation === "vertical";
  return (
    <div className="flex items-center gap-1" data-testid="simulate-layout">
      <Button
        size="sm"
        variant={layout.view3d ? "ghost" : "primary"}
        icon={<Box className="size-3.5" />}
        aria-label={layout.view3d ? "Hide the 3D view" : "Show the 3D view"}
        aria-pressed={!layout.view3d}
        onClick={() => onLayout({ view3d: !layout.view3d })}
      />
      <Button
        size="sm"
        variant="ghost"
        icon={vertical ? <Columns2 className="size-3.5" /> : <Rows2 className="size-3.5" />}
        aria-label={vertical ? "Place the cameras beside the 3D view" : "Place the cameras under the 3D view"}
        disabled={!layout.view3d || !layout.wall}
        onClick={() => onLayout({ orientation: vertical ? "horizontal" : "vertical" })}
      />
      {panel && (
        <Button
          size="sm"
          variant={layout.panel ? "ghost" : "primary"}
          icon={<PanelRight className="size-3.5" />}
          aria-label={layout.panel ? "Hide the controls panel" : "Show the controls panel"}
          aria-pressed={!layout.panel}
          onClick={() => onLayout({ panel: !layout.panel })}
        />
      )}
    </div>
  );
}

/**
 * The 3-D view and the camera wall, resizable (drag the divider, or focus it and use the arrow
 * keys); side by side, stacked, or one of them alone. In Evaluate the wall is the larger by
 * default, in Cell the view. Each workspace remembers its own size per orientation.
 */
export function SimulateSplit({
  owner,
  layout,
  viewport,
  current,
  poses,
  playhead,
  estimate,
  loading,
  wall,
}: {
  owner: LayoutOwner;
  layout: SimLayout;
  /** The studio's 3-D view. */
  viewport: ReactNode;
  current: Baked;
  poses: PoseSource | null;
  playhead: Playhead;
  /** The calibration's estimate drawn in the view, if any. */
  estimate: { cameras: readonly unknown[] } | null;
  loading: boolean;
  wall: ReactNode;
}) {
  const view = (
    <div
      className="relative h-full min-h-0 min-w-0"
      data-testid="viewport"
      data-estimate={estimate ? estimate.cameras.length : undefined}
    >
      {viewport}
      {loading && <div className="absolute top-2 left-2 text-xs text-fg-muted">Loading…</div>}
      <LaserHexagon scene={current.loaded.scene} session={current.session} poses={poses} playhead={playhead} />
    </div>
  );
  return (
    <div
      className="min-h-0 flex-1"
      data-testid="simulate-split"
      data-orientation={layout.orientation}
      data-view3d={layout.view3d}
    >
      {!layout.wall ? (
        view
      ) : layout.view3d ? (
        <SplitPane
          key={layout.orientation}
          orientation={layout.orientation}
          defaultSize={owner === "cell" ? "45%" : "40%"}
          minSize="20%"
          maxSize="80%"
          // v2: the wall's share grew from half to 60 %; a size kept from before would hide that.
          storageKey={`etendue-studio:${owner === "cell" ? "cell-split" : "simulate-split-v2"}:${layout.orientation}`}
          aria-label="Resize the 3D view and the cameras"
        >
          {[view, wall]}
        </SplitPane>
      ) : (
        wall
      )}
    </div>
  );
}
