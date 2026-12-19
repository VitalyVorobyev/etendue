import type { EnclosureSpec, PartSpec, SceneSpec } from "@etendue/wasm";
import { Button, Select } from "@vitavision/ui";

import { FACE_NAMES, type FaceName } from "../scene/enclosure";
import {
  type FaceMode,
  MAX_REFLECTANCE,
  faceMode,
  setEnclosureReflectance,
  setFaceMode,
  setFaceReflectance,
  setPartReflectance,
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

/** A part's reflectance; absent is the renderer's grey, `DEFAULT_PART_GREY`. */
export function PartDetails({ part, live, onEdit }: { part: PartSpec; live: LiveEdit | null; onEdit: OnEdit | null }) {
  const { id } = part;
  const set = part.reflectance != null;
  return (
    <Fold
      title="Surface"
      summary={set ? `ρ ${part.reflectance!.toFixed(2)}` : `default grey ${DEFAULT_PART_GREY}`}
      testId="part-surface"
    >
      <Rows>
        <RhoRow
          label="ρ"
          value={part.reflectance ?? DEFAULT_PART_GREY}
          live={live}
          change={(s, v) => setPartReflectance(s, id, v)}
        />
      </Rows>
      {set && onEdit && (
        <div className="pt-1">
          <Button
            size="sm"
            variant="ghost"
            onClick={() =>
              onEdit(`clear ${id} reflectance`, (d) => ({ ...d, scene: setPartReflectance(d.scene, id, null) }))
            }
          >
            Use the default grey
          </Button>
        </div>
      )}
    </Fold>
  );
}
