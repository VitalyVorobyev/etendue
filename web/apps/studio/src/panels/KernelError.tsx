/**
 * The one way the studio shows a kernel error (P23): in a pane, `KernelError` (an error callout
 * with the kernel's message and the document paths it names); for an action that failed,
 * `toastFailure` (an error toast with the same message). Every error goes through
 * `describeFailure` first, so a failure reads the same wherever it shows.
 */

import { Callout } from "@vitavision/ui";
import { toast } from "@vitavision/workbench";
import type { ReactNode } from "react";

import { type KernelFailure, describeFailure, failureLine } from "../kernel/etendue";

/**
 * `failure` in a pane: `title` says what was refused (default: the failure's own title). A string
 * is a failure already put in one line (`failureLine`), as the workspaces' analyses keep it.
 */
export function KernelError({
  failure: given,
  title,
  actions,
}: {
  failure: KernelFailure | string;
  title?: string | undefined;
  /** What to do about it (a button), below the message. */
  actions?: ReactNode;
}) {
  const failure = typeof given === "string" ? { title: "The kernel refused it", message: given, issues: [] } : given;
  return (
    <Callout tone="error" title={title ?? failure.title} actions={actions}>
      <div data-testid="kernel-error">
        <p>{failure.message}</p>
        {failure.issues.length > 0 && (
          <ul className="mt-1 list-disc pl-4 font-mono text-xs">
            {failure.issues.map((i) => (
              <li key={i.path + i.message}>
                {i.path}: {i.message}
              </li>
            ))}
          </ul>
        )}
      </div>
    </Callout>
  );
}

/** An action that failed: `title` says what (“Could not export”), the toast says why. */
export function toastFailure(title: string, error: unknown): void {
  toast({ title, description: failureLine(describeFailure(error)), tone: "error" });
}
