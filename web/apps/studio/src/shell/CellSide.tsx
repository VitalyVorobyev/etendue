/**
 * The right side of the Cell workspace: the Inspector of the selected element, or how the cameras'
 * image is made (`SimulatePanel`): one at a time, under one switch.
 */

import { SegmentedControl } from "@vitavision/ui";
import type { ReactNode } from "react";

import type { CellTab } from "../state/uiPrefs";

export function CellSide({
  tab,
  onTab,
  element,
  image,
}: {
  tab: CellTab;
  onTab: (tab: CellTab) => void;
  element: ReactNode;
  image: ReactNode;
}) {
  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="flex shrink-0 border-b border-line px-3 py-1.5" data-testid="cell-tabs">
        <SegmentedControl
          aria-label="Cell controls"
          size="sm"
          value={tab}
          options={[
            { value: "element", label: "Element" },
            { value: "image", label: "Camera image" },
          ]}
          onValueChange={(v) => (v === "element" || v === "image") && onTab(v)}
        />
      </div>
      <div className="min-h-0 flex-1 overflow-auto">{tab === "element" ? element : image}</div>
    </div>
  );
}
