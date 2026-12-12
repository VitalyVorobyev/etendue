/**
 * What the Real workspace twins: a real dataset (an id of the data root's `local/datasets.toml`,
 * or a folder with calibration-rs's `dataset.toml`), calibrated by etendue or read from
 * calibration-rs's export of it (`vcal run`'s `calibration.json`), and the twin's trials. The
 * datasets already twinned are kept in the datasets folder and listed to show again.
 */

import { Button, Callout, Field, NumberInput, ProgressBar, SegmentedControl, Select } from "@vitavision/ui";
import { FolderOpen, Play, Square } from "lucide-react";
import { type Dispatch, type SetStateAction, useEffect, useState } from "react";

import { type LocalDataset, pickReal, realDatasets } from "../kernel/real";
import type { RealRunner, RealState } from "../state/realRun";

/** The twin's trials by default: enough for its scatter, about a minute on a laptop. */
const TRIALS = 20;

type Source = "etendue" | "export";

/** The panel's choices, kept by the workspace so a workspace switch does not reset them. */
export interface RealForm {
  /** An id of `local/datasets.toml`, or a picked folder. */
  dataset: string;
  source: Source;
  exportPath: string | null;
  trials: number;
  seed: number;
}

export const REAL_FORM: RealForm = { dataset: "", source: "etendue", exportPath: null, trials: TRIALS, seed: 0 };

const name = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;

/** What a replay in flight on this dataset says of a run that would rewrite it. */
export const REPLAY_IN_FLIGHT = "A replay of this dataset is in flight.";

/** The folder a dataset (an id, or a picked folder) is kept in under `real/`, as the shell names it. */
export const keptFolderName = (dataset: string): string => name(dataset).replace(/[^\p{L}\p{N}._-]/gu, "_");

function progressLabel(state: RealState): string {
  const r = state.running;
  if (!r) return "";
  const p = r.progress;
  if (r.step === "calibrate") {
    return p ? `Detecting: ${p.done} of ${p.total} images` : "Reading the dataset…";
  }
  if (r.step === "twin") return p ? `Twin trials: ${p.done} of ${p.total}` : "Building the twin…";
  return p ? `Calibrating halves: ${p.done} of ${p.total}` : "Twinning the real run…";
}

export function RealPanel({
  runner,
  state,
  form,
  onForm,
  replaying,
}: {
  runner: RealRunner;
  state: RealState;
  form: RealForm;
  onForm: Dispatch<SetStateAction<RealForm>>;
  /** The folder of the dataset a replay in flight replays, if any. */
  replaying: string | null;
}) {
  const [datasets, setDatasets] = useState<LocalDataset[]>([]);
  const { dataset, source, exportPath, trials, seed } = form;
  const set = (patch: Partial<RealForm>) => onForm((f) => ({ ...f, ...patch }));
  const setDataset = (d: string) => set({ dataset: d });
  useEffect(() => {
    void realDatasets()
      .then((list) => {
        setDatasets(list);
        onForm((f) => (f.dataset ? f : { ...f, dataset: list.find((x) => x.found)?.id ?? "" }));
      })
      .catch(() => setDatasets([]));
    void runner.refresh();
  }, [runner, onForm]);

  const running = state.running;
  const twinning = running !== null && running.step !== "split_half";
  const picked = dataset.includes("/") || dataset.includes("\\");
  const options = [
    ...datasets.map((d) => ({
      value: d.id,
      label: d.id,
      ...(d.found ? {} : { disabled: true, note: "not in local/datasets.toml" }),
    })),
    ...(picked ? [{ value: dataset, label: name(dataset), note: "folder" }] : []),
  ];
  const blocked =
    dataset === ""
      ? "Choose a dataset"
      : source === "export" && exportPath === null
        ? "Choose the export"
        : replaying !== null && name(replaying) === keptFolderName(dataset)
          ? REPLAY_IN_FLIGHT
          : null;
  const p = running?.progress;
  return (
    <div className="flex min-h-0 flex-col gap-4 overflow-auto p-4" data-testid="real-panel">
      <h2 className="text-sm font-medium">Real dataset</h2>
      <p className="text-xs text-fg-muted">
        A calibration-rs dataset (its <span className="font-mono">dataset.toml</span>: images and robot poses). Its twin
        is the same cell simulated: the calibrated result as the truth, the real robot poses and the points the real
        detector found, observed with the noise the real residuals imply.
      </p>
      <Field label="Dataset">
        <div className="flex gap-2">
          <Select
            aria-label="Dataset"
            value={dataset}
            options={options}
            placeholder="Choose…"
            onValueChange={setDataset}
            disabled={running !== null}
          />
          <Button
            variant="ghost"
            size="sm"
            icon={<FolderOpen className="size-4" />}
            disabled={running !== null}
            onClick={() =>
              void pickReal("Choose a dataset folder (with dataset.toml)", false).then((p) => p && setDataset(p))
            }
          >
            Folder…
          </Button>
        </div>
      </Field>
      <Field label="Calibration">
        <SegmentedControl
          aria-label="Calibration"
          value={source}
          options={[
            { value: "etendue", label: "Calibrate" },
            { value: "export", label: "calibration-rs export" },
          ]}
          onValueChange={(v) => (v === "etendue" || v === "export") && set({ source: v })}
        />
      </Field>
      {source === "export" && (
        <div className="flex flex-wrap items-center gap-2 text-xs">
          <Button
            variant="ghost"
            size="sm"
            icon={<FolderOpen className="size-4" />}
            disabled={running !== null}
            onClick={() =>
              void pickReal("Choose calibration-rs's export (calibration.json)", true).then(
                (p) => p && set({ exportPath: p }),
              )
            }
          >
            Choose export…
          </Button>
          <span className="font-mono text-fg-muted" data-testid="real-export">
            {exportPath ? name(exportPath) : "none"}
          </span>
          <p className="basis-full text-fg-muted">
            A calibration-rs 1.0 export of this dataset, such as <span className="font-mono">vcal run</span>'s{" "}
            <span className="font-mono">calibration.json</span>: the dataset is detected, not calibrated again.
          </p>
        </div>
      )}
      <div className="grid grid-cols-2 gap-3">
        <Field label="Twin trials">
          <NumberInput
            value={trials}
            min={2}
            step={1}
            onValueChange={(v) => set({ trials: Math.max(2, Math.round(v)) })}
          />
        </Field>
        <Field label="Seed">
          <NumberInput value={seed} min={0} step={1} onValueChange={(v) => set({ seed: Math.max(0, Math.round(v)) })} />
        </Field>
      </div>
      <div>
        {twinning ? (
          <Button icon={<Square className="size-4" />} variant="ghost" onClick={runner.cancel}>
            Cancel
          </Button>
        ) : (
          <Button
            icon={<Play className="size-4" />}
            disabled={running !== null || blocked !== null}
            title={blocked ?? undefined}
            onClick={() =>
              void runner.start({ dataset, exportPath: source === "export" ? exportPath : null, trials, seed })
            }
          >
            Twin
          </Button>
        )}
        {blocked === REPLAY_IN_FLIGHT && (
          <p className="mt-1 text-[11px] text-fg-muted" data-testid="real-blocked">
            {blocked}
          </p>
        )}
      </div>
      {twinning && (
        <ProgressBar
          fraction={p && p.total > 0 ? p.done / p.total : 0}
          label={progressLabel(state)}
          aria-label="Real run"
        />
      )}
      {state.failure && (
        <Callout tone="error" title="The run failed">
          <p className="font-mono text-xs whitespace-pre-wrap">{state.failure}</p>
        </Callout>
      )}
      <section aria-label="Kept datasets" className="flex flex-col gap-2 border-t border-line pt-3">
        <h3 className="text-xs font-medium">Twinned before</h3>
        {state.kept.length === 0 ? (
          <p className="text-xs text-fg-muted">None yet: they are kept in the datasets folder, under real/.</p>
        ) : (
          <ul className="flex flex-col gap-1 text-xs" data-testid="real-kept">
            {state.kept.map((k) => (
              <li key={k.name} className="flex items-center gap-2">
                <Button variant="ghost" size="sm" disabled={running !== null} onClick={() => void runner.show(k)}>
                  {k.name}
                </Button>
                <span className="text-fg-muted">
                  {[
                    k.twin ? "twin" : "no twin",
                    k.split_half ? "split-half" : null,
                    k.replays.length > 0 ? `${k.replays.length} replay${k.replays.length === 1 ? "" : "s"}` : null,
                  ]
                    .filter(Boolean)
                    .join(", ")}
                  {state.shown === k.name ? " · shown" : ""}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>
    </div>
  );
}
