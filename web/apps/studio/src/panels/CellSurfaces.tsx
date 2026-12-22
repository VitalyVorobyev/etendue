import type { EnclosureSpec, SceneSpec } from "@etendue/wasm";
import { Button, Select } from "@vitavision/ui";

import { FACE_NAMES, type FaceName } from "../scene/enclosure";
import {
  type FaceMode,
  MAX_REFLECTANCE,
  faceMode,
  setEnclosureReflectance,
  setEnclosureSize,
  setFaceMode,
  setFaceReflectance,
} from "../scene/enclosureEdit";
import { DEFAULT_PART_GREY } from "../scene/PartMeshes";
import { Fold, RowLabel, Rows } from "./controls/Fold";
import { type Live, SliderRow } from "./controls/SliderRow";
import type { LiveEdit, OnEdit } from "./Inspector";

const RANGE = [0, MAX_REFLECTANCE] as const;
const MODES: { value: FaceMode; label: string }[] = [
  { value: "inherit", label: "as the walls" },
  { value: "matte", label: "matte, own ρ" },
  { value: "open", label: "open" },
];

/** A reflectance slider (ρ in `[0, 0.99]`) whose edit is `change(scene, ρ)`. */
function RhoRow({
  label,
  value,
  live,
  change,
}: {
  label: string;
  value: number;
  live: LiveEdit | null;
  change: (scene: SceneSpec, rho: number) => SceneSpec;
}) {
  const edit: Live<number> | null = live && {
    preview: (v) => live.preview(`set ${label}`, (d) => ({ ...d, scene: change(d.scene, v) })),
    commit: live.commit,
    cancel: live.cancel,
  };
  return <SliderRow label={label} value={value} range={RANGE} limits={RANGE} step={0.01} precision={2} live={edit} />;
}

function FaceRows({
  enclosure,
  name,
  live,
  onEdit,
}: {
  enclosure: EnclosureSpec;
  name: FaceName;
  live: LiveEdit | null;
  onEdit: OnEdit | null;
}) {
  const { id } = enclosure;
  const mode = faceMode(enclosure, name);
  const face = enclosure.faces?.[name];
  return (
    <>
      <RowLabel>{name.replace("_", " ")}</RowLabel>
      <Select
        aria-label={`${name} surface`}
        value={mode}
        options={MODES}
        disabled={onEdit === null}
        onValueChange={(m) =>
          onEdit?.(`set ${id} ${name}`, (d) => ({ ...d, scene: setFaceMode(d.scene, id, name, m as FaceMode) }))
        }
      />
      {face?.type === "matte" && (
        <RhoRow
          label={`${name.replace("_", " ")} ρ`}
          value={face.reflectance}
          live={live}
          change={(s, v) => setFaceReflectance(s, id, name, v)}
        />
      )}
    </>
  );
}

/** An enclosure's interior size. */
export function EnclosureSize({ enclosure, live }: { enclosure: EnclosureSpec; live: LiveEdit | null }) {
  const { id, size_m } = enclosure;
  return (
    <Fold
      title="Interior size"
      summary={`${size_m.map((v) => (v * 1000).toFixed(0)).join(" × ")} mm`}
      testId="enclosure-size"
    >
      <Rows>
        {(["x", "y", "height"] as const).map((label, axis) => (
          <SliderRow
            key={label}
            label={label}
            value={size_m[axis as 0 | 1 | 2]}
            scale={1000}
            unit="mm"
            precision={0}
            range={[200, 4000]}
            limits={[10, 20_000]}
            step={10}
            live={
              live && {
                preview: (v) =>
                  live.preview(`set ${id} size`, (d) => ({
                    ...d,
                    scene: setEnclosureSize(d.scene, id, axis as 0 | 1 | 2, v),
                  })),
                commit: live.commit,
                cancel: live.cancel,
              }
            }
          />
        ))}
      </Rows>
    </Fold>
  );
}

/** An enclosure's surfaces: the walls' reflectance and, per face, as the walls, its own, or open. */
export function EnclosureDetails({
  enclosure,
  live,
  onEdit,
}: {
  enclosure: EnclosureSpec;
  live: LiveEdit | null;
  onEdit: OnEdit | null;
}) {
  const { id } = enclosure;
  const differing = FACE_NAMES.filter((n) => faceMode(enclosure, n) !== "inherit").length;
  return (
    <Fold
      title="Surfaces"
      summary={`ρ ${enclosure.reflectance.toFixed(2)}${differing > 0 ? ` · ${differing} differ` : ""}`}
      testId="enclosure-surfaces"
    >
      <Rows>
        <RhoRow
          label="walls ρ"
          value={enclosure.reflectance}
          live={live}
          change={(s, v) => setEnclosureReflectance(s, id, v)}
        />
        {FACE_NAMES.map((name) => (
          <FaceRows key={name} enclosure={enclosure} name={name} live={live} onEdit={onEdit} />
        ))}
      </Rows>
    </Fold>
  );
}

/** A part's or a robot's reflectance; absent is the renderer's grey, `DEFAULT_PART_GREY`. */
export function SurfaceDetails({
  id,
  reflectance,
  change,
  live,
  onEdit,
  testId,
}: {
  id: string;
  reflectance: number | null;
  /** The scene with the reflectance of `id` set, or cleared. */
  change: (scene: SceneSpec, id: string, value: number | null) => SceneSpec;
  live: LiveEdit | null;
  onEdit: OnEdit | null;
  testId: string;
}) {
  return (
    <Fold
      title="Surface"
      summary={reflectance !== null ? `ρ ${reflectance.toFixed(2)}` : `default grey ${DEFAULT_PART_GREY}`}
      testId={testId}
    >
      <Rows>
        <RhoRow label="ρ" value={reflectance ?? DEFAULT_PART_GREY} live={live} change={(s, v) => change(s, id, v)} />
      </Rows>
      {reflectance !== null && onEdit && (
        <div className="pt-1">
          <Button
            size="sm"
            variant="ghost"
            onClick={() => onEdit(`clear ${id} reflectance`, (d) => ({ ...d, scene: change(d.scene, id, null) }))}
          >
            Use the default grey
          </Button>
        </div>
      )}
    </Fold>
  );
}
