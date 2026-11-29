/**
 * The desktop app's counterparts of `etendue export` and `etendue project check`: the shell runs
 * the CLI's library code (`src-tauri/src/tools.rs`), so the files and the findings are the CLI's.
 * In a browser neither exists, and the File menu leaves them out.
 */

import { Button, Callout, Dialog } from "@vitavision/ui";
import { toast } from "@vitavision/workbench";

import type { Baked } from "../kernel/etendue";
import { type ProjectCheck, checkProject, exportMotion, pickDirectory } from "../kernel/native";

/** Pick a folder and export `current`'s motion (of `robot`) into it. */
export async function exportMotionToFolder(current: Baked, robot: string | null): Promise<void> {
  const scenario = current.loaded.scenario;
  if (!scenario) return;
  const folder = await pickDirectory("Export the motion to a folder");
  if (folder === null) return;
  try {
    const lines = await exportMotion({
      scene: current.loaded.scene,
      origin: current.loaded.origin ?? null,
      scenario,
      robot,
      folder,
    });
    toast({ title: `Exported ${lines.length} files to ${folder}`, description: lines.join("\n"), tone: "success" });
  } catch (e) {
    toast({ title: "Could not export the motion", description: String(e), tone: "error" });
  }
}

/** The result of a project check, or why it could not run. */
export type CheckResult = { dir: string; check: ProjectCheck } | { dir: string; error: string };

/** Check the project in `dir`; never rejects. */
export async function runProjectCheck(dir: string): Promise<CheckResult> {
  try {
    return { dir, check: await checkProject(dir) };
  } catch (e) {
    return { dir, error: String(e) };
  }
}

/** The project check as the CLI words it: what the project holds, then its problems and notes. */
export function ProjectCheckDialog({ result, onClose }: { result: CheckResult | null; onClose: () => void }) {
  const r = result;
  const check = r && "check" in r ? r.check : null;
  const s = check?.summary;
  const library = s
    ? Object.entries(s.library)
        .map(([folder, n]) => `${n} ${folder}`)
        .join(", ") || "empty"
    : "";
  return (
    <Dialog
      open={result !== null}
      onOpenChange={(open) => !open && onClose()}
      title={s ? `Check ${s.name}` : "Check the project"}
      description={r?.dir}
      footer={<Button onClick={onClose}>Close</Button>}
    >
      <div className="space-y-2 text-sm" data-testid="project-check">
        {r && "error" in r && (
          <Callout tone="error" title="The project does not read">
            {r.error}
          </Callout>
        )}
        {check && s && (
          <>
            <p>
              {s.cells} cell(s), library {library}, {s.robots} robot(s).
            </p>
            {check.problems.length === 0 ? (
              <Callout tone="success" title="The project checks">
                Every cell loads and its scenario compiles; every library item and default checks.
              </Callout>
            ) : (
              <Callout tone="error" title={`${check.problems.length} problem(s)`}>
                <ul className="list-disc pl-4 font-mono text-xs">
                  {check.problems.map((p) => (
                    <li key={p}>{p}</li>
                  ))}
                </ul>
              </Callout>
            )}
            {s.notes.length > 0 && (
              <ul className="list-disc pl-4 text-xs text-fg-muted">
                {s.notes.map((n) => (
                  <li key={n}>note: {n}</li>
                ))}
              </ul>
            )}
          </>
        )}
      </div>
    </Dialog>
  );
}
