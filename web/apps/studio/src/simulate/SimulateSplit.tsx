import { Button } from "@vitavision/ui";
import { SplitPane } from "@vitavision/workbench";
import { Columns2, PanelLeft, PanelRight, Rows2 } from "lucide-react";
import { type ReactNode, useCallback, useState } from "react";

import { isTauri } from "../io/tauri";
import { type SimLayout, loadLayout, saveLayout } from "./wallLayout";

/** The Simulate layout, remembered across reloads. */
export function useSimLayout(): [SimLayout, (patch: Partial<SimLayout>) => void] {
  const [layout, setLayout] = useState<SimLayout>(() => loadLayout(isTauri()));
  const update = useCallback((patch: Partial<SimLayout>) => {
    setLayout((l) => {
      const next = { ...l, ...patch };
      saveLayout(next);
      return next;
    });
  }, []);
  return [layout, update];
}

/** Fold the side panels away and turn the split, for the Simulate bar. */
export function SimLayoutControls({
  layout,
  onLayout,
}: {
  layout: SimLayout;
  onLayout: (patch: Partial<SimLayout>) => void;
}) {
  const vertical = layout.orientation === "vertical";
  return (
    <div className="flex items-center gap-1" data-testid="simulate-layout">
      <Button
        size="sm"
        variant={layout.left ? "ghost" : "primary"}
        icon={<PanelLeft className="size-3.5" />}
        aria-label={layout.left ? "Hide the settings panel" : "Show the settings panel"}
        aria-pressed={!layout.left}
        onClick={() => onLayout({ left: !layout.left })}
      />
      <Button
        size="sm"
        variant="ghost"
        icon={vertical ? <Columns2 className="size-3.5" /> : <Rows2 className="size-3.5" />}
        aria-label={vertical ? "Place the cameras beside the 3D view" : "Place the cameras under the 3D view"}
        onClick={() => onLayout({ orientation: vertical ? "horizontal" : "vertical" })}
      />
      <Button
        size="sm"
        variant={layout.right ? "ghost" : "primary"}
        icon={<PanelRight className="size-3.5" />}
        aria-label={layout.right ? "Hide the results panel" : "Show the results panel"}
        aria-pressed={!layout.right}
        onClick={() => onLayout({ right: !layout.right })}
      />
    </div>
  );
}

/**
 * The 3-D view and the camera wall, equal by default and resizable (drag the divider, or focus
 * it and use the arrow keys); side by side or stacked. Each orientation remembers its own size.
 */
export function SimulateSplit({ layout, view, wall }: { layout: SimLayout; view: ReactNode; wall: ReactNode }) {
  return (
    <div className="min-h-0 flex-1" data-testid="simulate-split" data-orientation={layout.orientation}>
      <SplitPane
        key={layout.orientation}
        orientation={layout.orientation}
        defaultSize="50%"
        minSize="20%"
        maxSize="80%"
        storageKey={`etendue-studio:simulate-split:${layout.orientation}`}
        aria-label="Resize the 3D view and the cameras"
      >
        {[view, wall]}
      </SplitPane>
    </div>
  );
}
