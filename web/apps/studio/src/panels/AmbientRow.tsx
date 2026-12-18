import { Fold, Rows } from "./controls/Fold";
import { NumberRow } from "./controls/SliderRow";
import type { LiveEdit } from "./Inspector";
import type { SceneSpec } from "@etendue/wasm";
import { withAmbient } from "../lighting/ambient";
import { radiance } from "../units";

/**
 * The scene's ambient light, one row: the radiance of a uniform environment in W/(m²·sr) (0: none).
 * A surface that sees all of it is irradiated by π times that; a cover mirrors it.
 */
export function AmbientRow({ scene, live }: { scene: SceneSpec; live: LiveEdit | null }) {
  const value = scene.ambient?.radiance ?? 0;
  const edit = live && {
    preview: (v: number) =>
      live.preview("edit ambient light", (d) => ({ ...d, scene: withAmbient(d.scene, Math.max(0, v)) })),
    commit: live.commit,
    cancel: live.cancel,
  };
  return (
    <Fold title="Ambient light" summary={value > 0 ? radiance(value) : "none"} testId="ambient-light">
      <Rows>
        <NumberRow label="radiance" value={value} unit="W/(m²·sr)" precision={3} limits={[0, 1e4]} live={edit} />
      </Rows>
    </Fold>
  );
}
