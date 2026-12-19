import { Button, Callout, NumberInput, ProgressBar, Select, Table, ToggleChip } from "@vitavision/ui";
import { FileJson, FolderOpen, Play, Square, X } from "lucide-react";
import type { SceneSpec } from "@etendue/wasm";
import { useEffect, useState } from "react";

import { parentDir } from "../io/tauri";
import type { Baked } from "../kernel/etendue";
import {
  type BlenderStatus,
  type CameraSummary,
  type Dataset,
  type Stage,
  blenderStatus,
  pathExists,
  pickDirectory,
  pickJsonFiles,
  type DataRoot,
  dataRoot,
} from "../kernel/native";
import { type DatasetRunner, useDatasetRun } from "../state/datasetRun";
import { px } from "../units";
import { PathInput, RowHint, SwitchLine } from "../simulate/panel/controls";
import { DOC_WHY, type DocPlace, docOptions, resolveDocument, useCellDocs } from "../simulate/rendered/documents";
import { blurKey, blurRequest } from "../simulate/blur/store";
import { RowLabel, Rows } from "./controls/Fold";
import { useDatasetForm } from "./datasetForm";
import { type Existing, ReplaceDataset, existingDataset } from "./DatasetReplace";

export const STAGES: Record<Stage, string> = {
  ground_truth: "Ground truth",
  render: "Rendering",
  resample: "Resampling",
  detect: "Detecting",
  calibrate: "Calibrating",
};

/** Lines of the run log kept on screen. */
const LOG_LINES = 8;

/** The Images choice of a picture (no photometric document). */
const PICTURE = "picture";

/** Where a scene's dataset goes by default: `<datasets>/<example>` for the built-in examples
 * (never into `examples/`, which may be read-only) and for scenes that are not files (dropped,
 * or new), else `dataset/` beside the scene. */
function defaultOutput(origin: string | null, label: string, data: DataRoot | null): string {
  const datasets = data === null ? null : data.datasets.replace(/\/+$/, "");
  if (origin === null) return datasets === null ? "" : `${datasets}/${label.split("/").at(-1) || "scene"}`;
  const dir = parentDir(origin);
  const examples = data === null ? null : `${data.root.replace(/\/+$/, "")}/examples/`;
  if (datasets !== null && examples !== null && dir.startsWith(examples)) {
    return `${datasets}/${dir.slice(examples.length)}`;
  }
  return `${dir}/dataset`;
}

interface Defaults {
  output: string;
  sensor: string | null;
  blender: BlenderStatus | null;
}

/** The defaults for a scene, looked up once per scene file (or label, for a scene that is not a file). */
function useDefaults(origin: string | null, label: string): Defaults | null {
  const key = origin ?? `label:${label}`;
  const [found, setFound] = useState<{ key: string; value: Defaults } | null>(null);
  useEffect(() => {
    let live = true;
    const dir = origin === null ? null : parentDir(origin);
    void Promise.all([
      dataRoot().catch(() => null),
      dir === null ? false : pathExists(`${dir}/sensor_linear.json`).catch(() => false),
      blenderStatus(dir).catch(() => null),
    ]).then(([data, sensor, blender]) => {
      if (live) {
        setFound({
          key,
          value: {
            output: defaultOutput(origin, label, data),
            sensor: sensor && dir !== null ? `${dir}/sensor_linear.json` : null,
            blender,
          },
        });
      }
    });
    return () => {
      live = false;
    };
  }, [key, origin, label]);
  return found !== null && found.key === key ? found.value : null;
}

/** What the render's detection found against the truth, per camera (the views and the bias are the Results fold's). */
const COLUMNS = [
  { key: "camera", header: "Camera", cell: (r: CameraSummary) => r.camera },
  { key: "points", header: "Corners", numeric: true, cell: (r: CameraSummary) => r.points },
  {
    key: "wrong",
    header: "Mislabelled",
    numeric: true,
    cell: (r: CameraSummary) => r.mislabelled + r.unmatched,
  },
  { key: "rms", header: "RMS vs GT", numeric: true, cell: (r: CameraSummary) => `${px(r.rms_px, 4)}` },
  { key: "max", header: "Max", numeric: true, cell: (r: CameraSummary) => `${px(r.max_px, 3)}` },
];

/** Whether a target of `scene` is a ring grid. */
export function hasRinggrid(scene: SceneSpec): boolean {
  return (scene.targets ?? []).some((t) => t.geometry.type === "board" && t.geometry.board.kind === "ringgrid");
}

/**
 * Generate a synthetic dataset of the current scene and scenario with the native pipeline
 * (Tauri shell only): analytic ground truth, a Blender render of every capture, and corner
 * detection checked against the ground truth — `etendue gt`, `render` and `detect` in one run.
 */
export function DatasetPanel({
  current,
  dataset,
  runner,
  projectFolder = null,
  documents = null,
}: {
  current: Baked;
  dataset: Dataset | null;
  runner: DatasetRunner;
  /** A project's dataset folder for this scene (ADR 0009 `datasets/<cell>`), which wins over the defaults. */
  projectFolder?: string | null;
  /** Where the cell's photometric documents are (`simulate/rendered/documents`). */
  documents?: DocPlace | null;
}) {
  const { origin, scenario, scene, label } = current.loaded;
  const defaults = useDefaults(origin, label);
  const allCameras = (scene.cameras ?? []).map((c) => c.id);
  const ringgrid = hasRinggrid(scene);
  const [form, set] = useDatasetForm(origin ?? `label:${label}`);
  const { run, failure } = useDatasetRun(runner);
  const found = useCellDocs(documents);
  // A dataset already in the output folder, which Generate asks about before replacing it.
  const [existing, setExisting] = useState<Existing | null>(null);

  if (scenario === null) {
    return (
      <Callout tone="info" title="No scenario">
        Open a scenario with the scene, or import tool poses, to generate a dataset of its captures.
      </Callout>
    );
  }

  const output = form.output ?? projectFolder ?? defaults?.output ?? "";
  const sensor = form.sensor === undefined ? (defaults?.sensor ?? null) : form.sensor;
  const cameras = form.cameras ?? allCameras;
  const blender = defaults?.blender ?? null;
  const running = run !== null;
  // The images: the cell's photometric document (with the scene's ambient light), or a picture.
  const choice =
    form.photometric === null || found === null ? null : resolveDocument(found, allCameras, form.photometric ?? null);
  const docsPending = documents !== null && found === null;
  const asking = existing !== null && existing.output === output ? existing : null;

  const start = () => {
    setExisting(null);
    runner.start({
      scene,
      origin,
      scenario,
      output,
      render: form.render,
      samples: form.samples,
      supersample: form.supersample,
      sensor: choice ? null : sensor,
      cameras: cameras.length === allCameras.length ? [] : cameras,
      cpu: form.cpu,
      blender: null,
      allowBlenderVersion: false,
      ringgridPhotometric: form.ringgridPhotometric,
      ...(form.render && choice
        ? {
            photometric: {
              document: choice.doc.path,
              ...blurRequest(blurKey(origin ?? `label:${label}`, choice.doc.name)),
            },
          }
        : {}),
    });
  };
  // Never over a dataset without asking.
  const generate = () => void existingDataset(output).then((there) => (there === null ? start() : setExisting(there)));

  const step = run?.step ?? null;

  const many = allCameras.length > 4;
  return (
    <div className="flex min-w-0 flex-col gap-2" data-testid="dataset-panel">
      <Rows>
        <RowLabel title="Output folder">Output</RowLabel>
        <span className="flex min-w-0 items-center gap-1">
          <PathInput aria-label="Output folder" value={output} onChange={(e) => set({ output: e.target.value })} />
          <Button
            variant="ghost"
            className="size-6 px-0"
            icon={<FolderOpen className="size-3.5" />}
            aria-label="Choose the output folder…"
            title="Choose the output folder…"
            onClick={() => void pickDirectory("Dataset folder").then((d) => d !== null && set({ output: d }))}
            disabled={running}
          />
          {/* The hints' column, which this row has no need of: its button lines up with the sensor's. */}
          <span className="w-[18px] shrink-0" aria-hidden />
        </span>
      </Rows>
      <SwitchLine
        checked={form.render}
        onCheckedChange={(render) => set({ render })}
        label="Render with Blender"
        hint="Off: the analytic ground truth only (dataset.json, gt.json)."
        disabled={running}
      />
      {form.render && (
        <>
          <Rows>
            <RowLabel title="Samples per canonical pixel">Samples</RowLabel>
            <span className="flex min-w-0 items-center gap-1.5">
              <span className="w-14 shrink-0">
                <NumberInput
                  aria-label="Samples"
                  value={form.samples}
                  min={1}
                  step={1}
                  onValueChange={(v) => set({ samples: Math.round(v) })}
                  disabled={running}
                  className="h-6 text-xs"
                />
              </span>
              <span className="text-[11px] text-fg-muted">Supersampling</span>
              <span className="w-12 shrink-0">
                <NumberInput
                  aria-label="Supersampling"
                  value={form.supersample}
                  min={1}
                  step={1}
                  onValueChange={(supersample) => set({ supersample })}
                  disabled={running}
                  className="h-6 text-xs"
                />
              </span>
              <RowHint label="About samples and supersampling">
                Samples: Cycles samples per canonical pixel. Supersampling s: Blender renders s × s pixels per camera
                pixel (along each axis, at the image centre), then averages them.
              </RowHint>
            </span>
            <RowLabel title="Photometric document or picture">Images</RowLabel>
            <span className="flex min-w-0 items-center gap-1">
              <Select
                aria-label="Images"
                value={choice?.doc.name ?? PICTURE}
                onValueChange={(v) => set({ photometric: v === PICTURE ? null : v })}
                options={[...(found ? docOptions(found) : []), { value: PICTURE, label: "Picture (no photometry)" }]}
                disabled={running || docsPending}
                className="min-w-0 flex-1 text-xs [&>span:first-child]:truncate"
              />
              <RowHint label="About the images">
                A photometric document renders the camera equation (sensor, exposure, blur), lit by the scene&apos;s
                lights and its ambient light; the cell&apos;s own photometric.json, else the project&apos;s naming its
                cameras. A picture is lit by the scene&apos;s lights and a white world of radiance 1 (the scene&apos;s
                ambient is not used), in sRGB or through a sensor model.
              </RowHint>
            </span>
            {choice && (
              <>
                <span />
                <span className="min-w-0 truncate text-[11px] text-fg-muted" title={choice.doc.path}>
                  <span data-testid="dataset-doc-why">{DOC_WHY[choice.why]}</span> · its exposure, the scene&apos;s
                  ambient
                </span>
              </>
            )}
            {!choice && (
              <>
                <RowLabel title="Sensor model">Sensor</RowLabel>
                <span className="flex min-w-0 items-center gap-1">
                  <PathInput aria-label="Sensor model" value={sensor ?? ""} placeholder="none (sRGB)" readOnly />
                  <Button
                    variant="ghost"
                    className="size-6 px-0"
                    icon={<FileJson className="size-3.5" />}
                    aria-label="Choose a sensor model…"
                    title="Choose a sensor model…"
                    onClick={() =>
                      void pickJsonFiles("Sensor model", false).then(([p]) => p !== undefined && set({ sensor: p }))
                    }
                    disabled={running}
                  />
                  <Button
                    variant="ghost"
                    className="size-6 px-0"
                    icon={<X className="size-3.5" />}
                    aria-label="No sensor model"
                    title="No sensor model: sRGB images"
                    onClick={() => set({ sensor: null })}
                    disabled={running || sensor === null}
                  />
                  <RowHint label="About the sensor model">
                    None: sRGB images. A sensor gives linear raw images, best for calibration.
                  </RowHint>
                </span>
              </>
            )}
            <RowLabel>Cameras</RowLabel>
            <span className="flex min-w-0 flex-wrap items-center gap-1" role="group" aria-label="Cameras">
              {allCameras.map((id) => (
                <ToggleChip
                  key={id}
                  checked={cameras.includes(id)}
                  onCheckedChange={(on) => set({ cameras: on ? [...cameras, id] : cameras.filter((c) => c !== id) })}
                  disabled={running}
                  className="px-1.5 py-0.5 font-mono text-[11px]"
                >
                  {id}
                </ToggleChip>
              ))}
              {many && (
                <span className="ml-auto flex items-center gap-0.5">
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-6 px-1.5 text-[11px]"
                    onClick={() => set({ cameras: allCameras })}
                    disabled={running || cameras.length === allCameras.length}
                  >
                    all
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    className="h-6 px-1.5 text-[11px]"
                    onClick={() => set({ cameras: [] })}
                    disabled={running || cameras.length === 0}
                  >
                    none
                  </Button>
                </span>
              )}
            </span>
          </Rows>
          <SwitchLine
            checked={form.cpu}
            onCheckedChange={(cpu) => set({ cpu })}
            label="Render on the CPU"
            hint="Bit-exact between runs, and slower."
            disabled={running}
          />
          {ringgrid && (
            <SwitchLine
              checked={form.ringgridPhotometric}
              onCheckedChange={(ringgridPhotometric) => set({ ringgridPhotometric })}
              label="Photometric ring centres"
              hint="calibration-rs's fit of each marker's image. Off: the centres of the fitted ellipses, its default."
              disabled={running}
            />
          )}
        </>
      )}
      <div className="flex items-center gap-2">
        <Button
          variant="primary"
          icon={<Play className="size-3.5" />}
          loading={running}
          disabled={
            running ||
            asking !== null ||
            docsPending ||
            output === "" ||
            (form.render && (cameras.length === 0 || blender?.found === false))
          }
          onClick={generate}
        >
          Generate
        </Button>
        {running && (
          <Button variant="danger" icon={<Square className="size-3.5" />} onClick={runner.cancel}>
            Cancel
          </Button>
        )}
        {form.render && blender?.found === false && <span className="text-[11px] text-defect">Blender not found</span>}
        {blender?.message && (
          <span className="min-w-0 truncate text-[11px] text-warn" title={blender.message}>
            {blender.message}
          </span>
        )}
      </div>
      {asking && !running && <ReplaceDataset existing={asking} onReplace={start} onKeep={() => setExisting(null)} />}
      {running && (
        <ProgressBar
          fraction={step && step.total > 0 ? step.done / step.total : 0}
          label={step ? `${STAGES[step.stage]}: ${step.done} of ${step.total}` : "Starting…"}
          aria-label="Dataset generation"
        />
      )}
      {run && run.log.length > 0 && (
        <pre
          className="max-h-28 overflow-auto rounded border border-line bg-canvas p-1.5 font-mono text-[10px] text-fg-muted"
          data-testid="dataset-log"
        >
          {run.log.slice(-LOG_LINES).join("\n")}
        </pre>
      )}
      {failure && (
        <Callout tone="error" title="Dataset generation failed">
          <span className="whitespace-pre-wrap font-mono text-xs">{failure}</span>
        </Callout>
      )}
      {dataset && !running && (
        <div className="flex min-w-0 flex-col gap-1" data-testid="dataset-result">
          <div className="text-[11px] text-fg-muted">
            <span className="block truncate font-mono text-fg" title={dataset.output}>
              {dataset.output.split(/[\\/]/).at(-1)}
            </span>
            {dataset.gt.captures} captures, {dataset.gt.views} views, {dataset.gt.visible} visible points
            {dataset.render && ` · ${dataset.render.images} images`}
          </div>
          {dataset.detection.length > 0 && (
            <Table
              columns={COLUMNS}
              rows={dataset.detection}
              rowKey={(r) => r.camera}
              caption="Detection against the ground truth"
            />
          )}
        </div>
      )}
    </div>
  );
}
