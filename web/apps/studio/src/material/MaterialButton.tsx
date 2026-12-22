/** Opens the material view of a target's surface; nothing for a target without one. */

import type { SurfaceSpec, TargetSpec } from "@etendue/wasm";
import { Button } from "@vitavision/ui";
import { Suspense, lazy, useState } from "react";

/** Loaded when it is opened: it draws in 3-D. */
const MaterialDialog = lazy(() => import("./MaterialDialog").then((m) => ({ default: m.MaterialDialog })));

export function MaterialButton({
  target,
  set,
}: {
  target: TargetSpec;
  /** Apply a change of the target's `field`; `null` for a read-only view. */
  set: ((t: TargetSpec, field: string) => void) | null;
}) {
  const [open, setOpen] = useState(false);
  if (!target.surface) return null;
  const put = (next: SurfaceSpec | null, field: string) => {
    if (next) set?.({ ...target, surface: next }, field);
  };
  return (
    <>
      <Button size="sm" className="mt-2" onClick={() => setOpen(true)}>
        See how it reflects
      </Button>
      {open && (
        <Suspense fallback={null}>
          <MaterialDialog
            open
            onOpenChange={setOpen}
            surface={target.surface}
            put={set ? put : null}
            name={target.id}
          />
        </Suspense>
      )}
    </>
  );
}
