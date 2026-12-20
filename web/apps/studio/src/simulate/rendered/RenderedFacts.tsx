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
  const exposure = shown && exposureText(shown.photometric, laser);
  const lights = shown && lightsText(shown);
  return (
    <div className="flex min-w-0 flex-col gap-0.5 text-[11px] text-fg-muted" data-testid="rendered-facts">
      {exposure && (
        <span
          className="truncate"
          title={`${exposure}. Exposure time, the sensor's gain in digital numbers per electron, and its bit depth: what this render was made with.`}
          data-testid="rendered-exposure"
        >
          {exposure}
        </span>
      )}
      <span className="flex min-w-0 items-center gap-2">
        {lights && (
          <span
            className="min-w-0 truncate"
            title={`${lights}. The scene lights and their power, and the render's samples per pixel (spp).`}
            data-testid="rendered-lights"
          >
            {lights}
          </span>
        )}
        {shown && shown.problems.length > 0 && (
          <span className="shrink-0 text-warn" title={shown.problems.join("\n")}>
            {shown.problems.length} file(s) did not read
          </span>
        )}
        <span className="ml-auto shrink-0">
          <Badge tone="warning">synthetic render</Badge>
        </span>
      </span>
    </div>
  );
}
