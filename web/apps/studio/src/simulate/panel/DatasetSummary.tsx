/**
 * The Dataset fold's header line: the Blender the desktop app renders with (a dot and its
 * version; amber with the pin it misses, red when there is none) and the dataset's captures.
 */

import { StatusDot } from "@vitavision/ui";

import type { BlenderStatus } from "../../kernel/native";

export function DatasetSummary({
  blender,
  native,
  captures,
}: {
  blender: BlenderStatus | null;
  /** The desktop app: it renders with Blender. */
  native: boolean;
  /** The dataset's captures, or null without one. */
  captures: number | null;
}) {
  const data = captures === null ? "none" : `${captures} captures`;
  if (!native) return data;
  return (
    <span className="inline-flex min-w-0 items-center gap-1.5">
      <span data-testid="blender-status" title={blender ? (blender.message ?? blender.exe) : undefined}>
        {blender === null ? (
          <StatusDot tone="neutral" className="text-[11px]">
            Blender…
          </StatusDot>
        ) : blender.found ? (
          <StatusDot tone={blender.message === null ? "normal" : "warning"} className="text-[11px]">
            Blender {blender.version}
            {/* The shell matches the version to its pin (a series such as "5.2" takes 5.2.x) and reports a mismatch in `message`. */}
            {blender.pin !== null && blender.message !== null ? ` (pinned ${blender.pin})` : ""}
          </StatusDot>
        ) : (
          <StatusDot tone="defect" className="text-[11px]">
            no Blender
          </StatusDot>
        )}
      </span>
      <span aria-hidden>·</span>
      <span>{data}</span>
    </span>
  );
}
