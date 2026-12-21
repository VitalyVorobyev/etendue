/**
 * *Use this design* (ADR 0014): a station document from calib-light imported into the open
 * project through `etendue station import` (the shell runs etendue_cli's library,
 * `calib_light_import_station`), asking before it replaces files, then offering to open the
 * Simulate workspace, where the project's new photometric documents are found. The framed pages
 * cannot hand a document to the studio yet: the document is a file, picked here.
 */

import { Button, ConfirmDialog, Dialog } from "@vitavision/ui";
import { toast } from "@vitavision/workbench";
import { invoke } from "@tauri-apps/api/core";
import { FileInput } from "lucide-react";
import { useState } from "react";

import { pickJsonFiles } from "../kernel/native";
import { documentsChanged } from "../simulate/rendered/documents";
import { watts } from "../units";

/** What the shell's import reports (`etendue_cli::station_import::ImportReport`). */
export interface ImportReport {
  station: string;
  lights: string;
  power_w: number;
  document_power_w: number;
  rigs: { rig: string; photometric: string; f_number: number; provenance: [string, string][] }[];
  levels: string | null;
  assumptions: string[];
}

/** How an import ended (`calib_light::station::ImportOutcome`). */
export type ImportOutcome =
  | { kind: "imported"; report: ImportReport; files: string[] }
  | { kind: "would_replace"; files: string[] };

const fileName = (p: string): string => p.split(/[\\/]/).at(-1) ?? p;

export function ImportStation({
  project,
  onOpenSimulate,
}: {
  /** The open project's folder, if it can be written; null otherwise. */
  project: string | null;
  /** Show the Simulate workspace. */
  onOpenSimulate: () => void;
}) {
  const [running, setRunning] = useState(false);
  const [replace, setReplace] = useState<{ document: string; files: string[] } | null>(null);
  const [done, setDone] = useState<{ report: ImportReport; files: string[] } | null>(null);

  const run = async (document: string, replaceFiles: boolean) => {
    if (project === null) return;
    setRunning(true);
    try {
      const outcome = await invoke<ImportOutcome>("calib_light_import_station", {
        document,
        project,
        replace: replaceFiles,
      });
      if (outcome.kind === "would_replace") {
        setReplace({ document, files: outcome.files });
      } else {
        setReplace(null);
        setDone({ report: outcome.report, files: outcome.files });
        documentsChanged();
      }
    } catch (e) {
      setReplace(null);
      toast({ title: "Could not import the station document", description: String(e), tone: "error" });
    } finally {
      setRunning(false);
    }
  };

  const choose = async () => {
    const [document] = await pickJsonFiles("A station document (calib-light station-design --export)", false);
    if (document) await run(document, false);
  };

  return (
    <>
      <Button
        size="sm"
        icon={<FileInput className="size-3.5" />}
        loading={running}
        disabled={project === null}
        title={
          project === null
            ? "Open a project folder for writing first: the import writes into it."
            : "etendue station import: lights.json, photometric_<rig>.json, levels.json and import_report.json into the project"
        }
        onClick={() => void choose()}
        data-testid="light-import"
      >
        Import a station document into this project…
      </Button>
      <ConfirmDialog
        open={replace !== null}
        onOpenChange={(open) => !open && setReplace(null)}
        title="Replace the project's files?"
        description={`The import writes ${replace?.files.join(", ") ?? ""}, which the project has already. Replace them?`}
        confirmLabel="Replace"
        destructive
        loading={running}
        onConfirm={() => replace && void run(replace.document, true)}
      />
      <Dialog
        open={done !== null}
        onOpenChange={(open) => !open && setDone(null)}
        title={done ? `Imported station ${done.report.station}` : "Imported"}
        description="The project's photometric documents now include the design's: Render this pose and Generate use them."
        footer={
          <>
            <Button variant="ghost" onClick={() => setDone(null)}>
              Close
            </Button>
            <Button
              variant="primary"
              onClick={() => {
                setDone(null);
                onOpenSimulate();
              }}
            >
              Open Simulate
            </Button>
          </>
        }
      >
        {done && (
          <div className="flex flex-col gap-2 text-xs" data-testid="light-imported">
            <p>
              {done.files.length} files written: {done.files.join(", ")}.
            </p>
            <p>
              The light emits {watts(done.report.power_w)} (the document says {watts(done.report.document_power_w)}).{" "}
              {fileName(done.report.lights)} holds it as scene lights in the station frame: place them in the cell by
              the rig&apos;s pose.
            </p>
            <ul className="list-disc pl-4">
              {done.report.rigs.map((r) => (
                <li key={r.rig}>
                  {r.rig}: {fileName(r.photometric)} (levels for f/{r.f_number})
                </li>
              ))}
            </ul>
            {done.report.assumptions.length > 0 && (
              <p className="text-fg-muted">The design assumed: {done.report.assumptions.join("; ")}.</p>
            )}
          </div>
        )}
      </Dialog>
    </>
  );
}
