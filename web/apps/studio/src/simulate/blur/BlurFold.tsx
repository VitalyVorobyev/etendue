/**
 * "Blur", a fold of the camera wall's controls panel: whether each camera's image is blurred (the
 * photometric document's `blur.<camera>`), its floor, and the optics the blur takes (focus
 * distance, f-number, the entrance pupil's place, the sensor's tilt), with a preview of the blur
 * over the camera's image at the playhead's pose (`BlurMap`). The values are the camera's own (its
 * scene's optics) or the document's until changed here; a changed one is marked as an override
 * and has a way back. The kernel computes the preview (`blurField`), in the browser too.
 *
 * The edits are the studio's: they drive the preview and can be copied as the document's JSON,
 * but the render reads the photometric document on disk.
 */

import type { CameraSpec } from "@etendue/wasm";
import { Button, Select, Switch } from "@vitavision/ui";
import type { Playhead } from "@vitavision/workbench";
import { RotateCcw } from "lucide-react";

import type { Baked } from "../../kernel/etendue";
import type { PoseSource } from "../../kernel/posed";
import { useCellDocs, resolveDocument, type DocPlace } from "../rendered/documents";
import { usePoseSettings } from "../rendered/renderPoseStore";
import { OverrideMark, Setting, SettingField, SettingRows } from "../rendered/PoseSetting";
import { wallStore } from "../wallStore";
import { useStore } from "../../state/externalStore";
import { BlurMap } from "./BlurMap";
import {
  type BlurDoc,
  OPTICS_FIELDS,
  blurDocOf,
  effectiveOptics,
  isBlurred,
  isOverridden,
  previewSettings,
  resetOptics,
  sceneOptics,
  setBlur,
  setFloor,
  setOptics,
} from "./model";
import { blurKey, useBlurSettings } from "./store";
import { flatTarget, useBlurPreview } from "./useBlurPreview";

export function BlurFold({
  current,
  playhead,
  poses,
  project,
}: {
  current: Baked;
  playhead: Playhead;
  poses: PoseSource | null;
  project: DocPlace | null;
}) {
  const { scene, origin, label } = current.loaded;
  const cameras = scene.cameras ?? [];
  const cell = origin ?? `label:${label}`;
  const [{ chosen }] = usePoseSettings(cell);
  const found = useCellDocs(project);
  const choice = found
    ? resolveDocument(
        found,
        cameras.map((c) => c.id),
        chosen,
      )
    : null;
  const base = blurDocOf(choice?.doc ?? null);
  const { edited, camera: picked, edit, revert, chooseCamera } = useBlurSettings(blurKey(cell, choice?.doc.name ?? ""));
  const doc = edited ?? base;
  const focus = useStore(wallStore).focus;
  const spec: CameraSpec | undefined =
    cameras.find((c) => c.id === (focus ?? picked)) ?? cameras.find((c) => c.id === picked) ?? cameras[0];
  if (!spec) return <p className="text-xs text-fg-muted">The cell has no camera.</p>;

  const on = isBlurred(doc, spec.id);
  const change = (f: (d: BlurDoc) => BlurDoc) => edit(f, base);
  return (
    <div className="flex min-w-0 flex-col gap-2 text-[11px] text-fg-muted" data-testid="blur-fold">
      {cameras.length > 1 && (
        <Select
          aria-label="Blur camera"
          value={spec.id}
          onValueChange={chooseCamera}
          options={cameras.map((c) => ({ value: c.id, label: `${c.id}${isBlurred(doc, c.id) ? " · blur" : ""}` }))}
          className="text-xs"
        />
      )}
      <Switch
        checked={on}
        onCheckedChange={(v) =>
          change((d) => setBlur(d, spec, v, targetDistance(current, poses, playhead.get(), spec.id)))
        }
        label={<span className="text-[11px] text-fg-muted">Blur {spec.id}</span>}
        className="items-center gap-1.5"
        data-testid="blur-switch"
      />
      <p className="text-fg-subtle" data-testid="blur-source">
        {choice ? `Document ${choice.doc.name}` : "No photometric document"}
        {edited ? ", edited here" : ""}. {on ? "" : "Off: this camera's images stay sharp."}
      </p>
      <p className="text-fg-subtle">
        These settings apply to renders started from the studio this session; Copy JSON keeps them in the document.
      </p>
      {on && <Controls doc={doc} spec={spec} change={change} />}
      {on && (
        <div className="flex items-center gap-2">
          <Button
            size="sm"
            variant="ghost"
            onClick={() => void copyJson(doc, spec.id)}
            title="Copy this camera's blur and optics as the document's JSON"
          >
            Copy JSON
          </Button>
          {edited && (
            <Button size="sm" variant="ghost" icon={<RotateCcw className="size-3" />} onClick={revert}>
              Revert all
            </Button>
          )}
        </div>
      )}
      {on && <Preview current={current} poses={poses} playhead={playhead} doc={doc} spec={spec} />}
    </div>
  );
}

function Controls({
  doc,
  spec,
  change,
}: {
  doc: BlurDoc;
  spec: CameraSpec;
  change: (f: (d: BlurDoc) => BlurDoc) => void;
}) {
  const optics = effectiveOptics(doc, spec);
  const own = sceneOptics(spec);
  const over = isOverridden(doc, spec.id);
  return (
    <SettingRows>
      <span className="min-w-0 truncate">floor σ</span>
      <SettingField
        name="blur floor"
        unit="px"
        scale={1}
        shown={doc.blur[spec.id]?.floor_sigma_px ?? 0}
        min={0}
        onValue={(v) => change((d) => setFloor(d, spec.id, v))}
        disabled={false}
      />
      <span />
      {optics === null ? (
        <span className="col-span-3 text-warn">No optics: the scene states none and the document gives none.</span>
      ) : (
        OPTICS_FIELDS.filter((f) => !f.statedOnly || own === null).map((f) =>
          own !== null ? (
            <Setting
              key={f.key}
              name={f.label}
              unit={f.unit}
              scale={f.scale}
              document={f.get(own)}
              value={Math.abs(f.get(optics) - f.get(own)) > 1e-12 ? f.get(optics) : null}
              min={f.min}
              onValue={(v) =>
                change((d) => {
                  const next = f.set(effectiveOptics(d, spec) ?? optics, v ?? f.get(own));
                  return JSON.stringify(next) === JSON.stringify(own) ? resetOptics(d, spec) : setOptics(d, spec, next);
                })
              }
              disabled={false}
            />
          ) : (
            <div key={f.key} className="contents" data-testid={`setting-${f.label}`}>
              <span className="min-w-0 truncate">{f.label}</span>
              <SettingField
                name={f.label}
                unit={f.unit}
                scale={f.scale}
                shown={f.get(optics)}
                min={f.min}
                onValue={(v) => change((d) => setOptics(d, spec, f.set(effectiveOptics(d, spec) ?? optics, v)))}
                disabled={false}
              />
              <span />
            </div>
          ),
        )
      )}
      {own !== null && over && (
        <>
          <span className="col-span-2 flex items-center gap-1">
            <OverrideMark text="optics overridden" />
            <span>blur optics differ from the camera&apos;s</span>
          </span>
          <Button
            size="sm"
            variant="ghost"
            className="size-6 justify-self-end px-0"
            icon={<RotateCcw className="size-3" />}
            aria-label="Reset blur optics to the camera's"
            title="Reset to the camera's optics"
            onClick={() => change((d) => resetOptics(d, spec))}
          />
        </>
      )}
      {own === null && optics !== null && (
        <span className="col-span-3 text-fg-subtle">Optics stated for the blur only: the scene camera has none.</span>
      )}
    </SettingRows>
  );
}

function Preview({
  current,
  poses,
  playhead,
  doc,
  spec,
}: {
  current: Baked;
  poses: PoseSource | null;
  playhead: Playhead;
  doc: BlurDoc;
  spec: CameraSpec;
}) {
  const settings = previewSettings(doc, spec.id);
  const { view, kernelAt } = useBlurPreview(current, poses, playhead, spec.id, settings);
  if (view === null) return null;
  if (view.status === "unavailable")
    return (
      <p className="text-fg-muted" data-testid="blur-unavailable">
        {view.reason}
      </p>
    );
  return <BlurMap view={view} image={{ width: spec.resolution[0], height: spec.resolution[1] }} kernelAt={kernelAt} />;
}

async function copyJson(doc: BlurDoc, id: string): Promise<void> {
  const text = JSON.stringify(
    { blur: { [id]: doc.blur[id] }, optics: doc.optics[id] ? { [id]: doc.optics[id] } : undefined },
    null,
    2,
  );
  await navigator.clipboard?.writeText(text);
}

/** The distance from camera `id` to the cell's first flat target at sample `k`, metres; undefined where unknown. */
function targetDistance(current: Baked, poses: PoseSource | null, k: number, id: string): number | undefined {
  const target = flatTarget(current.loaded.scene, current.session);
  const cam = poses?.pose(id, k)?.translation;
  const tgt = target === null ? undefined : poses?.pose(target, k)?.translation;
  if (!cam || !tgt) return undefined;
  const d = Math.hypot(cam[0] - tgt[0], cam[1] - tgt[1], cam[2] - tgt[2]);
  return d > 0.01 ? Math.round(d * 1000) / 1000 : undefined;
}
