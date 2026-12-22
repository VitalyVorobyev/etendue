/** A robot in the Inspector: its joints with their rest pose and limits, and its links' surface. */

import type { SceneSpec } from "@etendue/wasm";
import { NumberInput, ReadoutStrip, Table } from "@vitavision/ui";

import type { Baked } from "../kernel/etendue";
import { setRobot } from "../scene/edit";
import { DEG, deg, withUnit } from "../units";
import { Fold } from "./controls/Fold";
import type { LiveEdit } from "./Inspector";

export function RobotDetails({
  current,
  scene,
  id,
  k,
  live,
}: {
  current: Baked;
  scene: SceneSpec;
  id: string;
  k: number;
  live: LiveEdit | null;
}) {
  const r = current.baked.robots.findIndex((x) => x.id === id);
  const loaded = current.loaded.robots.find((x) => x.id === id)!;
  const spec = scene.robots?.find((x) => x.id === id);
  const q = current.baked.samples[k]?.joint_positions[r] ?? [];
  const initial = spec?.initial_q ?? loaded.manifest.joints.map(() => 0);
  const rows = loaded.manifest.joints.map((j, i) => ({ ...j, i, q: q[i] ?? 0 }));
  const setInitial = (i: number, v: number) =>
    live?.preview(`set ${id} rest pose`, (d) => ({
      ...d,
      scene: setRobot(d.scene, id, (x) => ({ ...x, initial_q: initial.map((old, j) => (j === i ? v : old)) })),
    }));
  return (
    <Fold title={loaded.manifest.name} summary={`${loaded.manifest.joints.length} joints`}>
      <ReadoutStrip
        items={[
          { label: "base", value: loaded.manifest.base_link },
          { label: "tcp", value: loaded.manifest.tcp_link },
        ]}
      />
      <Table
        rows={rows}
        rowKey={(row) => row.name}
        columns={[
          { key: "name", header: "joint", cell: (row) => row.name },
          { key: "q", header: "q", numeric: true, cell: (row) => `${deg(row.q, 1)}` },
          {
            key: "rest",
            header: "rest",
            numeric: true,
            cell: (row) =>
              live ? (
                <NumberInput
                  aria-label={`${row.name} rest position`}
                  className="h-6 w-20 text-xs tabular-nums"
                  value={(initial[row.i] ?? 0) * DEG}
                  precision={1}
                  unit="°"
                  min={row.lower * DEG}
                  max={row.upper * DEG}
                  onValueChange={(v) => setInitial(row.i, v / DEG)}
                  onBlur={live.commit}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") live.commit();
                    if (e.key === "Escape") live.cancel();
                  }}
                />
              ) : (
                `${withUnit((initial[row.i] ?? 0) * DEG, 1, "°")}`
              ),
          },
          {
            key: "range",
            header: "limits",
            numeric: true,
            cell: (row) =>
              row.lower === -row.upper ? `±${deg(row.upper, 0)}` : `${deg(row.lower, 0)} … ${deg(row.upper, 0)}`,
          },
        ]}
      />
    </Fold>
  );
}
