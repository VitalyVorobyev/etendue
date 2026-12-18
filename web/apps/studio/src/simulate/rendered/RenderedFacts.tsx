/**
 * What the rendered frames on the wall were made with, in the controls panel: the exposure and
 * gain of the frame kind shown, the scene lights and the samples, all from the dataset's own files,
 * and the files that did not read. Labelled as a synthetic render.
 */

import { Badge } from "@vitavision/ui";
import { type Playhead, usePlayhead } from "@vitavision/workbench";

import type { DatasetIndex } from "../../kernel/renderedDataset";
import { exposureText, lightsText } from "./RenderedBar";

export function RenderedFacts({
  index,
  pose,
  playhead,
  laser,
}: {
  index: DatasetIndex | null;
  pose: { index: DatasetIndex; at: (k: number) => boolean } | null;
  playhead: Playhead;
  laser: boolean;
}) {
  const k = usePlayhead(playhead);
  const shown = pose !== null && pose.at(k) ? pose.index : index;
  return (
    <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[11px] text-fg-muted" data-testid="rendered-facts">
      <Badge tone="warning">synthetic render</Badge>
      {shown && <span data-testid="rendered-exposure">{exposureText(shown.photometric, laser)}</span>}
      {shown && <span data-testid="rendered-lights">{lightsText(shown)}</span>}
      {shown && shown.problems.length > 0 && (
        <span className="text-warn" title={shown.problems.join("\n")}>
          {shown.problems.length} file(s) did not read
        </span>
      )}
    </div>
  );
}
