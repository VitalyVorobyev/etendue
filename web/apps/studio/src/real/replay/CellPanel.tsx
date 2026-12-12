/**
 * The replay's cell (P24e): a real run (the one the Twin view shows) rebuilt under a light table,
 * lit, imaged and calibrated as the real data was (`etendue real replay`). The panel edits the
 * photometric cell, loads and saves it as a file, and starts the replay; a browser edits and saves
 * the cell but cannot replay.
 */

import { Button, Callout } from "@vitavision/ui";
import { FileDown, FileUp, RotateCcw } from "lucide-react";
import { type Dispatch, type SetStateAction, useEffect, useRef, useState } from "react";

import { download } from "../../io/export";
import type { Project } from "../../io/project";
import { parentDir } from "../../io/tauri";
import { type BlenderStatus, blenderStatus, dataRoot, pickJsonFiles, saveDialog, writeText } from "../../kernel/native";
import { readText } from "../../kernel/real";
import type { RealState } from "../../state/realRun";
import { type ReplayRunner, type ReplayState } from "../../state/replayRun";
import {
  DEFAULT_CELL,
  cellProblems,
  cellText,
  coverModelRefusal,
  defaultCoverModel,
  moveCell,
  parseCell,
  replayRefusal,
} from "./cell";
import { LensFold, SensorFold, TableFold } from "./CellFolds";
import { type ReplayForm, cellFolder, useResolved } from "./form";
import { keptName, nameProblem } from "./names";
import { KeptReplays, RunControls } from "./RunControls";
import { RenderFold, TargetFold } from "./TargetFolds";

/** What a browser says of a replay, as of the other native-only runs. */
export const DESKTOP_ONLY = "Replays run in the desktop app.";

const fileName = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
const trim = (path: string) => path.replace(/[\\/]+$/, "");
/** Whether `path` is in a replay's folder (`…/replays/<name>/…`). */
const inReplay = (path: string) => /[\\/]replays[\\/][^\\/]+[\\/]/.test(path);

/** The examples folder and Blender, looked up once (the desktop app). */
function useNative(native: boolean): { examples: string | null; blender: BlenderStatus | null } {
  const [found, setFound] = useState<{ examples: string | null; blender: BlenderStatus | null }>({
    examples: null,
    blender: null,
  });
  useEffect(() => {
    if (!native) return;
    let live = true;
    void Promise.all([dataRoot().catch(() => null), blenderStatus(null).catch(() => null)]).then(([root, blender]) => {
      if (live) setFound({ examples: root ? `${trim(root.root)}/examples` : null, blender });
    });
    return () => {
      live = false;
    };
  }, [native]);
  return found;
}

export function CellPanel({
  form,
  onForm,
  real,
  replay,
  runner,
  project,
  native,
}: {
  form: ReplayForm;
  onForm: Dispatch<SetStateAction<ReplayForm>>;
  /** The real run shown (the Twin view's), its kept runs, and whether a real run is in flight. */
  real: RealState;
  replay: ReplayState;
  runner: ReplayRunner;
  project: Project | null;
  native: boolean;
}) {
  const { cell, origin, name, cpu, coverModel } = form;
  const set = (patch: Partial<ReplayForm>) => onForm((f) => ({ ...f, ...patch }));
  const { examples, blender } = useNative(native);
  const folder = cellFolder(origin, examples);
  const resolved = useResolved(cell, project, folder, native ? readText : null);
  const [fileError, setFileError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const calibrated = real.calibrated;
  const topology = calibrated?.topology ?? null;
  const hasCover = resolved.surface ? resolved.surface.cover != null : null;
  const effective = coverModel ?? defaultCoverModel(hasCover ?? false);
  const coverRefusal = topology === null ? null : coverModelRefusal(effective, hasCover, topology);
  const problems = cellProblems(cell, resolved.surface ?? null);
  const nameError = nameProblem(name);
  const dataset = calibrated ? trim(parentDir(calibrated.run)) : null;
  const kept = dataset ? (real.kept.find((k) => trim(k.folder) === dataset)?.replays ?? []) : [];
  const replaces = nameError === null ? keptName(name, kept) : null;
  // A replay in flight is this panel's only when it replays the dataset shown.
  const other = replay.running !== null && replay.running.dataset !== dataset ? replay.running : null;
  const state: ReplayState = other ? { ...replay, running: null } : replay;
  const running = state.running !== null;
  const blocked = !native
    ? DESKTOP_ONLY
    : other !== null
      ? `A replay of ${fileName(other.dataset)} is in flight.`
      : calibrated === null
        ? "Show a real dataset first: calibrate one, or show one kept (Twin)."
        : (replayRefusal(calibrated.topology) ??
          (real.running !== null
            ? "A real run is in flight."
            : Object.keys(problems).length > 0
              ? "The cell has fields to fix (marked in red)."
              : (nameError ?? coverRefusal ?? (blender?.found === false ? "Blender not found." : null))));
  const onCell = running ? null : (next: typeof cell) => set({ cell: next });
  // Where a saved cell goes by default: beside the file it came from, unless that is a replay's
  // folder (which the next replay under its name replaces), else the dataset's folder.
  const saveIn = origin !== null && !inReplay(origin) ? parentDir(origin) : (dataset ?? folder);

  const load = async () => {
    setFileError(null);
    if (!native) {
      input.current?.click();
      return;
    }
    try {
      const [path] = await pickJsonFiles("Load a photometric cell", false);
      if (path === undefined) return;
      set({ cell: parseCell(await readText(path)), origin: path });
    } catch (e) {
      setFileError(e instanceof Error ? e.message : String(e));
    }
  };
  const save = async () => {
    setFileError(null);
    if (!native) {
      download({ name: "cell.json", text: cellText(cell), type: "application/json" });
      return;
    }
    try {
      const path = await saveDialog("Save the photometric cell", "cell.json", ["json"], saveIn);
      if (path === null) return;
      const moved = folder === null ? cell : moveCell(cell, folder, parentDir(path));
      await writeText(path, cellText(moved));
      set({ cell: moved, origin: path });
    } catch (e) {
      setFileError(e instanceof Error ? e.message : String(e));
    }
  };

  return (
    <div className="flex min-h-0 flex-col gap-3 overflow-auto pb-4" data-testid="replay-panel">
      <div className="flex flex-col gap-2 px-3 pt-3">
        <h2 className="text-sm font-medium">Replay under a light table</h2>
        <p className="text-xs text-fg-muted">
          The real run's cameras, rig, hand-eye and robot poses, with a light table, a sensor and a target surface:
          rendered at every recorded pose, then detected and calibrated as the real data was. Its calibration is set
          against the real one, its truth.
        </p>
        {!native && (
          <Callout tone="info" title="Replays run in the desktop app">
            Rendering and calibrating a replay need the desktop app. Here you can edit a cell and save it.
          </Callout>
        )}
        {native && (
          <p className="text-xs" data-testid="replay-run">
            {calibrated ? (
              <>
                Real run: <span className="font-mono">{calibrated.dataset}</span>{" "}
                <span className="text-fg-muted">
                  · {calibrated.topology} · {calibrated.usable_views} views
                </span>
              </>
            ) : (
              <span className="text-fg-muted">No real run shown: calibrate a dataset, or show one kept (Twin).</span>
            )}
          </p>
        )}
        <div className="flex flex-wrap items-center gap-1">
          <Button
            size="sm"
            variant="ghost"
            icon={<FileUp className="size-3.5" />}
            disabled={running}
            onClick={() => void load()}
          >
            Load cell…
          </Button>
          <Button size="sm" variant="ghost" icon={<FileDown className="size-3.5" />} onClick={() => void save()}>
            Save cell…
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<RotateCcw className="size-3.5" />}
            disabled={running}
            onClick={() => set({ cell: DEFAULT_CELL, origin: null })}
          >
            Example
          </Button>
          <span className="ml-auto truncate font-mono text-[11px] text-fg-muted" data-testid="cell-origin">
            {origin ? fileName(origin) : "cell_table.json (example)"}
          </span>
          <input
            ref={input}
            type="file"
            accept=".json,application/json"
            className="hidden"
            aria-label="Cell file"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = "";
              if (file)
                void file
                  .text()
                  .then((text) => set({ cell: parseCell(text), origin: null }))
                  .catch((err: unknown) => setFileError(err instanceof Error ? err.message : String(err)));
            }}
          />
        </div>
        {fileError && (
          <Callout tone="error" title="The cell file">
            <p className="font-mono text-xs whitespace-pre-wrap">{fileError}</p>
          </Callout>
        )}
      </div>
      <div>
        <TableFold cell={cell} onCell={onCell} problems={problems} />
        <LensFold cell={cell} onCell={onCell} problems={problems} />
        <SensorFold cell={cell} onCell={onCell} problems={problems} sensor={resolved.sensor} project={project} />
        <TargetFold cell={cell} onCell={onCell} problems={problems} surface={resolved.surface} project={project} />
        <RenderFold
          cell={cell}
          onCell={onCell}
          problems={problems}
          cpu={cpu}
          onCpu={(v) => set({ cpu: v })}
          coverModel={coverModel}
          onCoverModel={(m) => set({ coverModel: m })}
          coverRefusal={coverRefusal}
          hasCover={hasCover}
          topology={topology}
        />
      </div>
      <RunControls
        state={state}
        name={name}
        replaces={replaces}
        onName={(n) => set({ name: n })}
        nameError={nameError}
        blocked={blocked}
        blender={blender}
        native={native}
        onStart={() =>
          calibrated &&
          void runner.start({ run: calibrated.run, name: replaces ?? name, cell, origin, cpu, coverModel })
        }
        onCancel={runner.cancel}
      />
      {native && dataset && (
        <KeptReplays
          names={kept}
          shown={replay.shown?.dataset === dataset ? replay.shown.name : null}
          disabled={running}
          onShow={(n) => void runner.show(`${dataset}/replays/${n}`, n)}
        />
      )}
    </div>
  );
}
