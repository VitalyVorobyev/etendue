/**
 * The Library workspace as the shell shows it: the components, the Head and the Rig Designer, and
 * the stations and robots, under one row of tabs. Something placed in the scene from here is
 * selected in the Cell workspace.
 */

import type { LibraryItem } from "@etendue/wasm";
import { SegmentedControl } from "@vitavision/ui";
import { type ReactNode, useMemo } from "react";

import type { Baked } from "../kernel/etendue";
import { useOpticsWorkspace } from "../optics/Workspace";
import { useRigsWorkspace } from "../rigs/Workspace";
import { addComponentToScene, addStationToScene } from "../scene/place";
import type { Studio, StudioState } from "../state/studio";
import { type LibraryTab, isLibraryTab } from "../state/uiPrefs";
import { StationPresetsPanel } from "./ComponentEditors";
import { useLibraryWorkspace } from "./Workspace";

const TABS: { value: LibraryTab; label: string }[] = [
  { value: "components", label: "Components" },
  { value: "head", label: "Head Designer" },
  { value: "rig", label: "Rig Designer" },
  { value: "stations", label: "Stations & Robots" },
];

export interface LibraryPane {
  left: ReactNode;
  main: ReactNode;
  right: ReactNode;
  dialogs: ReactNode;
  leftLabel: string;
  rightLabel: string;
}

export function useLibraryPane({
  active,
  tab,
  onTab,
  studio,
  state,
  selected,
  onPlaced,
}: {
  active: boolean;
  tab: LibraryTab;
  onTab: (tab: LibraryTab) => void;
  studio: Studio;
  state: StudioState;
  /** The selected frame: what is placed attaches to it, else to the world. */
  selected: string | null;
  /** The item was placed as `id`: show it. */
  onPlaced: (id: string) => void;
}): LibraryPane {
  const { project, loading } = state;
  const current: Baked | null = state.current;
  const parent = selected !== null && current?.baked.frames.includes(selected) ? selected : "world";
  const design = { studio, project, current, loading, parent, onPlaced };
  const optics = useOpticsWorkspace({ ...design, active: active && tab === "head" });
  const rigs = useRigsWorkspace({ ...design, active: active && tab === "rig" });
  const placed = (id: string | null | undefined) => {
    if (id) onPlaced(id);
  };
  const actions = useMemo(
    () => ({
      onOpenDesigner: (kind: "head" | "rig") => onTab(kind),
      onAddToScene: (item: LibraryItem) => placed(addComponentToScene(studio, project, parent, item)),
    }),
    // eslint-disable-next-line react-hooks/exhaustive-deps -- `studio`, `onTab` and `onPlaced` wrap stable setters; only called in library actions
    [parent, project],
  );
  const components = useLibraryWorkspace(studio, state, actions, active);
  const panes = {
    components: { left: components.list, main: components.detail, right: components.layers },
    head: optics,
    rig: rigs,
    stations: {
      left: null,
      main: (
        <StationPresetsPanel
          canAddToScene={current !== null}
          onAddStation={(kind) => placed(addStationToScene(studio, kind))}
        />
      ),
      right: null,
    },
  }[tab];
  return {
    left: panes.left,
    main: (
      <div className="flex h-full min-h-0 flex-col">
        <div
          className="flex shrink-0 items-center gap-3 border-b border-line bg-surface px-3 py-1.5"
          data-testid="library-tabs"
        >
          <SegmentedControl
            aria-label="Library view"
            size="sm"
            value={tab}
            options={TABS}
            onValueChange={(v) => isLibraryTab(v) && onTab(v)}
          />
        </div>
        <div className="min-h-0 flex-1 overflow-auto">{panes.main}</div>
      </div>
    ),
    right: panes.right,
    dialogs: components.dialogs,
    leftLabel: tab === "components" ? "Library items" : "Design",
    rightLabel: tab === "components" ? "Layers" : "Figures",
  };
}
