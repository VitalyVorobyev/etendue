import {
  Button,
  Callout,
  Checkbox,
  Field,
  Input,
  NumberInput,
  ProgressBar,
  StatusDot,
  Switch,
  Table,
} from "@vitavision/ui";
import { FolderOpen, Play, Square } from "lucide-react";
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

export const STAGES: Record<Stage, string> = {
  ground_truth: "Ground truth",
  render: "Rendering",
  resample: "Resampling",
  detect: "Detecting",
  calibrate: "Calibrating",
};

/** Lines of the run log kept on screen. */
const LOG_LINES = 8;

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

/** Everything the form edits, all optional until the user touches it (defaults fill in). */
interface Form {
  output?: string;
  sensor?: string | null;
  render: boolean;
  samples: number;
  supersample: number;
  cameras: string[] | null;
  cpu: boolean;
  /** A ring grid's centres from calibration-rs's photometric fit, not from the ellipses. */
  ringgridPhotometric: boolean;
}

const COLUMNS = [
  { key: "camera", header: "Camera", cell: (r: CameraSummary) => r.camera },
  { key: "ok", header: "Views ok", numeric: true, cell: (r: CameraSummary) => `${r.ok}/${r.views}` },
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
}: {
  current: Baked;
  dataset: Dataset | null;
  runner: DatasetRunner;
  /** A project's dataset folder for this scene (ADR 0009 `datasets/<cell>`), which wins over the defaults. */
  projectFolder?: string | null;
}) {
  const { origin, scenario, scene, label } = current.loaded;
  const defaults = useDefaults(origin, label);
  const allCameras = (scene.cameras ?? []).map((c) => c.id);
  const ringgrid = hasRinggrid(scene);
  const [form, setForm] = useState<Form>({
    render: true,
    samples: 16,
    supersample: 4,
    cameras: null,
    cpu: false,
    ringgridPhotometric: false,
  });
  const { run, failure } = useDatasetRun(runner);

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

  const start = () =>
    runner.start({
      scene,
      origin,
      scenario,
      output,
      render: form.render,
      samples: form.samples,
      supersample: form.supersample,
      sensor,
      cameras: cameras.length === allCameras.length ? [] : cameras,
      cpu: form.cpu,
      blender: null,
      allowBlenderVersion: false,
      ringgridPhotometric: form.ringgridPhotometric,
    });

  const step = run?.step ?? null;
  const set = (patch: Partial<Form>) => setForm((f) => ({ ...f, ...patch }));

  return (
    <div className="flex h-full min-h-0 flex-wrap gap-4 overflow-auto" data-testid="dataset-panel">
      <div className="flex w-96 max-w-full shrink-0 flex-col gap-3">
        <div className="flex items-center gap-2 text-xs" data-testid="blender-status">
          {blender === null ? (
            <StatusDot tone="neutral">Looking for Blender…</StatusDot>
          ) : blender.found ? (
            <StatusDot tone={blender.message === null ? "normal" : "warning"}>
              Blender {blender.version}
              {/* The shell matches the version to its pin (a series such as "5.2" takes 5.2.x) and reports a mismatch in `message`. */}
              {blender.pin !== null && blender.message !== null ? ` (pinned ${blender.pin})` : ""}
            </StatusDot>
          ) : (
            <StatusDot tone="defect">Blender not found</StatusDot>
          )}
          {blender?.message && (
            <span className="truncate text-fg-muted" title={blender.message}>
              {blender.message}
            </span>
          )}
        </div>
        <Field label="Output folder">
          <div className="flex gap-2">
            <Input value={output} onChange={(e) => set({ output: e.target.value })} className="font-mono text-xs" />
            <Button
              icon={<FolderOpen className="size-4" />}
              onClick={() => void pickDirectory("Dataset folder").then((d) => d !== null && set({ output: d }))}
              disabled={running}
            >
              Choose…
            </Button>
          </div>
        </Field>
        <Switch
          checked={form.render}
          onCheckedChange={(render) => set({ render })}
          label="Render with Blender"
          description="Off: the analytic ground truth only (dataset.json, gt.json)."
          disabled={running}
        />
        {form.render && (
          <>
            <div className="grid grid-cols-2 gap-3">
              <Field label="Samples" annotation="per canonical pixel">
                <NumberInput
                  value={form.samples}
                  min={1}
                  step={1}
                  onValueChange={(v) => set({ samples: Math.round(v) })}
                  disabled={running}
                />
              </Field>
              <Field label="Supersampling" annotation="s">
                <NumberInput
                  value={form.supersample}
                  min={1}
                  step={1}
                  onValueChange={(supersample) => set({ supersample })}
                  disabled={running}
                />
              </Field>
            </div>
            <Field
              label="Sensor model"
              description="None: sRGB images. A sensor gives linear raw images, best for calibration."
            >
              <div className="flex gap-2">
                <Input value={sensor ?? ""} placeholder="none (sRGB)" readOnly className="font-mono text-xs" />
                <Button
                  onClick={() =>
                    void pickJsonFiles("Sensor model", false).then(([p]) => p !== undefined && set({ sensor: p }))
                  }
                  disabled={running}
                >
                  Choose…
                </Button>
                <Button variant="ghost" onClick={() => set({ sensor: null })} disabled={running || sensor === null}>
                  Clear
                </Button>
              </div>
            </Field>
            <Field label="Cameras" as="group">
              <div className="flex flex-wrap gap-3">
                {allCameras.map((id) => (
                  <Checkbox
                    key={id}
                    label={id}
                    checked={cameras.includes(id)}
                    onCheckedChange={(on) => set({ cameras: on ? [...cameras, id] : cameras.filter((c) => c !== id) })}
                    disabled={running}
                  />
                ))}
              </div>
            </Field>
            <Switch
              checked={form.cpu}
              onCheckedChange={(cpu) => set({ cpu })}
              label="Render on the CPU"
              description="Bit-exact between runs, and slower."
              disabled={running}
            />
            {ringgrid && (
              <Switch
                checked={form.ringgridPhotometric}
                onCheckedChange={(ringgridPhotometric) => set({ ringgridPhotometric })}
                label="Photometric ring centres"
                description="calibration-rs's fit of each marker's image. Off: the centres of the fitted ellipses, its default."
                disabled={running}
              />
            )}
          </>
        )}
        <div className="flex gap-2">
          <Button
            variant="primary"
            icon={<Play className="size-4" />}
            loading={running}
            disabled={running || output === "" || (form.render && (cameras.length === 0 || blender?.found === false))}
            onClick={start}
          >
            Generate
          </Button>
          {running && (
            <Button variant="danger" icon={<Square className="size-4" />} onClick={runner.cancel}>
              Cancel
            </Button>
          )}
        </div>
      </div>
      <div className="flex min-w-72 flex-1 flex-col gap-3">
        {running && (
          <ProgressBar
            fraction={step && step.total > 0 ? step.done / step.total : 0}
            label={step ? `${STAGES[step.stage]}: ${step.done} of ${step.total}` : "Starting…"}
            aria-label="Dataset generation"
          />
        )}
        {run && run.log.length > 0 && (
          <pre
            className="max-h-40 overflow-auto rounded border border-line bg-canvas p-2 font-mono text-[11px] text-fg-muted"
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
          <div className="flex flex-col gap-2" data-testid="dataset-result">
            <div className="text-xs text-fg-muted">
              <span className="font-mono text-fg">{dataset.output}</span> · {dataset.gt.captures} captures,{" "}
              {dataset.gt.views} views, {dataset.gt.visible} visible points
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
    </div>
  );
}
