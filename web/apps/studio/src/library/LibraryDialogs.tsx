/**
 * Supporting dialogs and layer overview panels for the Library workspace (`Workspace.tsx`),
 * split out to keep each module well below the repository line budget.
 */

import { type LibraryItem, validateLibraryItem } from "@etendue/wasm";
import { Button, Callout, Dialog, Field, Input, Select } from "@vitavision/ui";
import { FolderInput } from "lucide-react";
import { type ReactNode, useState } from "react";

import { canOpenFolders } from "../io/folder";
import { LIBRARY_FOLDERS, LIBRARY_VERSION, type LibraryKind, kindOf } from "../io/project";
import { isTauri } from "../io/tauri";
import type { Studio, StudioState } from "../state/studio";
import { type Entry, KIND_LABEL, KINDS, LAYER_LABEL, freeId, idFrom } from "./browse";
import { newPart } from "./templates";

export interface Writable {
  bank: string | null;
  project: string | null;
}

export function LayerCard({
  title,
  name,
  location,
  count,
  note,
  action,
}: {
  title: string;
  name: string | null;
  location: string | null;
  count: number | null;
  note: string | null;
  action?: ReactNode;
}) {
  return (
    <section className="space-y-1 rounded border border-line p-2" aria-label={title}>
      <div className="flex items-center gap-2">
        <h3 className="flex-1 font-medium text-fg">{title}</h3>
        {count !== null && <span className="font-mono text-fg-muted">{count === 1 ? "1 item" : `${count} items`}</span>}
      </div>
      {name && <p className="text-fg">{name}</p>}
      {location && (
        <p className="truncate font-mono text-[11px] text-fg-muted" title={location}>
          {location}
        </p>
      )}
      {note && <p className="text-fg-muted">{note}</p>}
      {action}
    </section>
  );
}

/** The three layers: where each is, how many items it holds, and any load warnings. */
export function Layers({ state, studio, writable }: { state: StudioState; studio: Studio; writable: Writable }) {
  const { project, bank, builtin } = state;
  const isBuiltin = project !== null && builtin !== null && project.own === builtin;
  const problems = [
    ...(project?.problems.filter((p) => p.path.includes("library/")) ?? []).map((p) => ({ ...p, layer: "project" })),
    ...(bank?.problems ?? []).map((p) => ({ ...p, layer: "bank" })),
  ];
  return (
    <div className="space-y-4 p-3 text-xs" data-testid="library-layers">
      <LayerCard
        title="Project"
        name={isBuiltin ? null : (project?.manifest.name ?? null)}
        location={isBuiltin ? null : (project?.location ?? null)}
        count={isBuiltin ? null : (project?.own.size ?? null)}
        note={writable.project}
      />
      <LayerCard
        title="Bank"
        name={bank?.manifest.name ?? null}
        location={bank?.location ?? null}
        count={bank?.library.size ?? null}
        note={writable.bank}
        action={
          !isTauri() && canOpenFolders() ? (
            <Button
              size="sm"
              variant="ghost"
              icon={<FolderInput className="size-3.5" />}
              onClick={() => void studio.chooseBank()}
            >
              {bank ? "Choose another…" : "Choose bank folder…"}
            </Button>
          ) : null
        }
      />
      <LayerCard
        title="Built-in"
        name="Shipped with the studio"
        location={null}
        count={builtin?.size ?? null}
        note="Read-only."
      />
      <p className="text-fg-muted">
        A project sees its own items first, then the bank&apos;s, then the built-ins. Using an item in a project copies
        it there, so the project keeps working without the bank.
      </p>
      {problems.length > 0 && (
        <Callout tone="warning" title="Files that did not read">
          <ul className="space-y-1 font-mono">
            {problems.map((p) => (
              <li key={`${p.layer}:${p.path}`}>
                {p.layer}: {p.path}: {p.message}
              </li>
            ))}
          </ul>
        </Callout>
      )}
    </div>
  );
}

/** Dialog to create a new library component or duplicate an existing one into a writable store. */
export function ItemDialog({
  dialog,
  onOpenChange,
  state,
  studio,
  writable,
  onCreated,
}: {
  dialog: { mode: "new" } | { mode: "copy"; from: Entry };
  onOpenChange: (open: boolean) => void;
  state: StudioState;
  studio: Studio;
  writable: Writable;
  onCreated: (key: string) => void;
}) {
  const from = dialog.mode === "copy" ? dialog.from : null;
  const stores = (["bank", "project"] as const).filter((s) => writable[s] === null);
  const [store, setStore] = useState<"bank" | "project">(
    from?.layer === "project" && stores.includes("project") ? "project" : (stores[0] ?? "bank"),
  );
  const [kind, setKind] = useState<LibraryKind>(from ? from.kind : "lens");
  const initialName = from ? `${from.item.name} copy` : "New lens";
  const [name, setName] = useState(initialName);
  const folder = LIBRARY_FOLDERS[kind];
  const taken = (store === "bank" ? state.bank?.library : state.project?.own) ?? new Map<string, LibraryItem>();
  const [id, setId] = useState(() => freeId(initialName, folder, taken));
  const [idTouched, setIdTouched] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const onName = (next: string) => {
    setName(next);
    if (!idTouched) setId(freeId(next, folder, taken));
  };

  const validId = /^[a-z0-9][a-z0-9_-]*$/.test(id);
  const conflict = taken.has(`${folder}/${id}`);
  const submit = async () => {
    setFailure(null);
    setBusy(true);
    try {
      const part = from
        ? Object.fromEntries(
            Object.entries(from.item).filter(
              ([k]) => !["version", "id", "name", "description", "source", "origin"].includes(k),
            ),
          )
        : newPart(kind, state.project);
      const item: LibraryItem = {
        version: LIBRARY_VERSION,
        id,
        name: name.trim() || id,
        ...(from?.item.description ? { description: from.item.description } : {}),
        ...(from?.item.source ? { source: from.item.source } : {}),
        ...part,
      };
      validateLibraryItem(item);
      const ok = await studio.putItem(store, item);
      if (ok) {
        onCreated(`${store}:${folder}/${id}`);
        onOpenChange(false);
      }
    } catch (e) {
      setFailure(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open
      onOpenChange={onOpenChange}
      title={from ? `Duplicate ${from.item.name}` : "New library item"}
      description={
        from
          ? "Copy this item into a writable layer under a new id."
          : "Create a new hardware part, target, head, rig, or calibration procedure."
      }
      footer={
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={() => onOpenChange(false)}>
            Cancel
          </Button>
          <Button
            variant="primary"
            disabled={stores.length === 0 || !validId || conflict || busy || name.trim() === ""}
            onClick={() => void submit()}
          >
            {from ? "Duplicate" : "Create"}
          </Button>
        </div>
      }
    >
      <div className="space-y-3">
        {stores.length > 1 && (
          <Field label="Layer">
            <Select
              aria-label="Layer"
              value={store}
              options={stores.map((s) => ({ value: s, label: LAYER_LABEL[s] }))}
              onValueChange={(v) => (v === "bank" || v === "project") && setStore(v)}
            />
          </Field>
        )}
        {!from && (
          <Field label="Kind">
            <Select
              aria-label="Component kind"
              value={kind}
              options={KINDS.map((k) => ({ value: k, label: KIND_LABEL[k][0] }))}
              onValueChange={(v) => {
                if (v && v in LIBRARY_FOLDERS) {
                  const nextKind = v as LibraryKind;
                  setKind(nextKind);
                  const nextName = `New ${KIND_LABEL[nextKind][0].toLowerCase()}`;
                  setName(nextName);
                  setId(freeId(nextName, LIBRARY_FOLDERS[nextKind], taken));
                  setIdTouched(false);
                }
              }}
            />
          </Field>
        )}
        <Field label="Name" error={name.trim() === "" ? "A name is required." : undefined}>
          <Input aria-label="Name" value={name} onChange={(e) => onName(e.target.value)} />
        </Field>
        <Field
          label={`Id (in ${folder}/)`}
          error={
            !validId
              ? "Lowercase letters, digits, _ and - only."
              : conflict
                ? "That id is already in this layer."
                : undefined
          }
        >
          <Input
            aria-label="Id"
            value={id}
            onChange={(e) => {
              setIdTouched(true);
              setId(idFrom(e.target.value));
            }}
          />
        </Field>
        {failure && (
          <Callout tone="error" title="Could not create item">
            {failure}
          </Callout>
        )}
      </div>
    </Dialog>
  );
}

/** Whether `entry`'s kind currently supports direct one-click placement in Scene. */
export function canAddEntryToScene(item: LibraryItem): boolean {
  const k = kindOf(item);
  return k === "camera" || k === "target" || k === "head" || k === "rig";
}
