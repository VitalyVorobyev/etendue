/**
 * The Library workspace: browse, create, and visually edit every reusable system component
 * (sensors, lenses, lasers, cameras, targets, heads, rigs, mounts, procedures), with Raw JSON
 * collapsed for power users and 1-click Add to Scene actions.
 */

import { type LibraryItem, validateLibraryItem } from "@etendue/wasm";
import { Badge, Button, Callout, ConfirmDialog, Input, Select, Textarea } from "@vitavision/ui";
import { Copy, FileUp, FolderInput, PackagePlus, Plus, RefreshCw, Save, Trash2 } from "lucide-react";
import { type ReactNode, useMemo, useRef, useState } from "react";

import { ProcedureEditor } from "../calibrate/ProcedureEditor";
import { jsonText } from "../io/export";
import { isTauri } from "../io/tauri";
import { type Layer, type LibraryKind } from "../io/project";
import { pickJsonFiles } from "../kernel/native";
import { readText } from "../kernel/real";
import { Fold } from "../panels/controls/Fold";
import type { Store, Studio, StudioState } from "../state/studio";
import {
  type Entry,
  type Filter,
  KIND_LABEL,
  KINDS,
  LAYER_LABEL,
  NO_FILTER,
  byKind,
  deleteBlocker,
  entries,
  filterEntries,
  reselect,
} from "./browse";
import { CameraTemplateForm, HeadLibraryPreview, RigLibraryPreview, TargetLibraryForm } from "./ComponentEditors";
import { ItemDialog, Layers, type Writable, canAddEntryToScene } from "./LibraryDialogs";
import { GeneralForm, LaserForm, LensForm, MountForm, SensorForm, SourceForm } from "./PartForms";

export interface LibraryWorkspace {
  list: ReactNode;
  detail: ReactNode;
  layers: ReactNode;
  dialogs: ReactNode;
}

export interface LibraryActions {
  onOpenDesigner?: (kind: "head" | "rig") => void;
  onAddToScene?: (item: LibraryItem) => void;
}

function writableOf(state: StudioState): Writable {
  const { project, bank, builtin } = state;
  const isBuiltin = project !== null && builtin !== null && project.own === builtin;
  return {
    bank: bank
      ? bank.write === null
        ? "Read-only here."
        : null
      : isTauri()
        ? "Could not open the user bank."
        : "Choose a bank folder first.",
    project: !project
      ? "No project is open."
      : isBuiltin
        ? "Built-in examples are read-only; open or create a project to write here."
        : project.write === null
          ? "Read-only here."
          : null,
  };
}

export function useLibraryWorkspace(
  studio: Studio,
  state: StudioState,
  actions?: LibraryActions,
  active = true,
): LibraryWorkspace {
  const [filter, setFilter] = useState<Filter>(NO_FILTER);
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [draft, setDraft] = useState<{ key: string; item: LibraryItem; text: string } | null>(null);
  const [discardTarget, setDiscardTarget] = useState<Entry | null>(null);
  const [dialog, setDialog] = useState<{ mode: "new" } | { mode: "copy"; from: Entry } | null>(null);
  const importInput = useRef<HTMLInputElement>(null);

  const all = useMemo(
    () => (active ? entries(state.project, state.bank, state.builtin) : []),
    [active, state.project, state.bank, state.builtin],
  );
  const shown = useMemo(() => (active ? filterEntries(all, filter) : []), [active, all, filter]);
  const groups = useMemo(() => (active ? byKind(shown) : []), [active, shown]);
  const selected = useMemo(() => reselect(all, selectedKey), [all, selectedKey]);
  const writable = useMemo(() => writableOf(state), [state]);

  const activeDraft = selected && draft?.key === selected.key ? draft : null;
  const currentItem = activeDraft?.item ?? selected?.item ?? null;
  const currentText = activeDraft?.text ?? (selected ? jsonText(selected.item) : "");
  const dirty = activeDraft !== null && currentText !== jsonText(selected!.item);

  const select = (entry: Entry) => {
    if (dirty && selected && entry.key !== selected.key) {
      setDiscardTarget(entry);
      return;
    }
    setSelectedKey(entry.key);
    setDraft(null);
  };

  const updateItem = (next: LibraryItem) => {
    if (!selected) return;
    setDraft({ key: selected.key, item: next, text: jsonText(next) });
  };

  const updateJson = (text: string) => {
    if (!selected) return;
    try {
      const parsed = JSON.parse(text) as LibraryItem;
      setDraft({ key: selected.key, item: parsed, text });
    } catch {
      setDraft({ key: selected.key, item: currentItem ?? selected.item, text });
    }
  };

  const importStore: Store = writable.bank === null ? "bank" : "project";
  const importFiles = () => {
    if (isTauri()) {
      void pickJsonFiles("Import library JSON files", true).then(async (paths: string[]) => {
        if (paths.length === 0) return;
        const files = await Promise.all(
          paths.map(async (p: string) => ({ name: p.split(/[/\\]/).at(-1) ?? p, text: await readText(p) })),
        );
        void studio.importItems(importStore, files);
      });
    } else {
      importInput.current?.click();
    }
  };

  if (!active) return { list: null, detail: null, layers: null, dialogs: null };

  const list = (
    <div className="flex h-full min-h-0 flex-col" data-testid="library-list">
      <div className="flex flex-col gap-2 border-b border-line p-2">
        <div className="flex items-center gap-1">
          <Input
            type="search"
            aria-label="Filter the library"
            placeholder="Filter components…"
            value={filter.text}
            onChange={(e) => setFilter((f) => ({ ...f, text: e.target.value }))}
            className="min-w-0 flex-1"
          />
          <Button
            size="sm"
            variant="primary"
            icon={<Plus className="size-3.5" />}
            disabled={writable.bank !== null && writable.project !== null}
            onClick={() => setDialog({ mode: "new" })}
          >
            New…
          </Button>
          <Button size="sm" variant="ghost" icon={<FileUp className="size-3.5" />} onClick={importFiles}>
            Import…
          </Button>
          <input
            ref={importInput}
            type="file"
            accept=".json,application/json"
            multiple
            className="hidden"
            onChange={(e) => {
              const list = Array.from(e.target.files ?? []);
              e.target.value = "";
              if (list.length > 0) {
                void Promise.all(list.map(async (f) => ({ name: f.name, text: await f.text() }))).then((files) =>
                  studio.importItems(importStore, files),
                );
              }
            }}
          />
        </div>
        <div className="grid grid-cols-2 gap-1.5">
          <Select
            aria-label="Kind"
            value={filter.kind}
            options={[
              { value: "all", label: "All kinds" },
              ...KINDS.map((k) => ({ value: k, label: KIND_LABEL[k][1] })),
            ]}
            onValueChange={(v) => setFilter((f) => ({ ...f, kind: (v || "all") as LibraryKind | "all" }))}
          />
          <Select
            aria-label="Layer"
            value={filter.layer}
            options={[
              { value: "all", label: "All layers" },
              { value: "project", label: "Project" },
              { value: "bank", label: "Bank" },
              { value: "builtin", label: "Built-in" },
            ]}
            onValueChange={(v) => setFilter((f) => ({ ...f, layer: (v || "all") as Layer | "all" }))}
          />
        </div>
      </div>
      <div className="min-h-0 flex-1 overflow-auto p-1">
        {groups.length === 0 ? (
          <p className="p-3 text-xs text-fg-muted">No components match.</p>
        ) : (
          groups.map(([kind, es]) => (
            <div key={kind} className="mb-2">
              <div className="px-2 py-1 text-[11px] font-medium uppercase tracking-wide text-fg-subtle">
                {KIND_LABEL[kind][1]} ({es.length})
              </div>
              {es.map((e) => {
                const isSelected = selected?.key === e.key;
                return (
                  <button
                    key={e.key}
                    type="button"
                    data-testid="library-row"
                    data-layer={e.layer}
                    data-ref={e.ref}
                    aria-current={isSelected}
                    onClick={() => select(e)}
                    className={`flex w-full items-center gap-2 rounded px-2 py-1.5 text-left text-xs ${
                      isSelected ? "bg-surface-raised font-medium text-fg" : "text-fg hover:bg-surface-raised/60"
                    }`}
                  >
                    <span className="min-w-0 flex-1 truncate">{e.item.name}</span>
                    <div className="flex shrink-0 items-center gap-1">
                      {e.stale && <Badge tone="warning">stale</Badge>}
                      {e.hides.length > 0 && <Badge>hides {e.hides.join(", ")}</Badge>}
                      {e.hiddenBy && <Badge>hidden by {e.hiddenBy}</Badge>}
                      <Badge>{LAYER_LABEL[e.layer]}</Badge>
                    </div>
                  </button>
                );
              })}
            </div>
          ))
        )}
      </div>
    </div>
  );

  const detail =
    selected && currentItem ? (
      <Detail
        entry={selected}
        item={currentItem}
        text={currentText}
        dirty={dirty}
        all={all}
        state={state}
        studio={studio}
        writable={writable}
        actions={actions}
        onItem={updateItem}
        onText={updateJson}
        onSaved={() => setDraft(null)}
        onDuplicate={() => setDialog({ mode: "copy", from: selected })}
        onSelectKey={setSelectedKey}
      />
    ) : (
      <div className="grid h-full place-items-center p-6 text-xs text-fg-muted" data-testid="library-detail">
        <div className="max-w-sm space-y-2 text-center">
          <p className="font-medium text-fg">Select a system component</p>
          <p>
            Edit cameras, lenses, sensors, lasers, targets, heads, rigs, and calibration procedures visually, or add
            them directly to your Scene.
          </p>
        </div>
      </div>
    );

  const layers = <Layers state={state} studio={studio} writable={writable} />;
  const dialogs = (
    <>
      {dialog && (
        <ItemDialog
          dialog={dialog}
          onOpenChange={(open) => !open && setDialog(null)}
          state={state}
          studio={studio}
          writable={writable}
          onCreated={(k) => {
            setSelectedKey(k);
            setDraft(null);
          }}
        />
      )}
      <ConfirmDialog
        open={discardTarget !== null}
        onOpenChange={(open) => !open && setDiscardTarget(null)}
        title="Discard unsaved changes?"
        description={`${selected?.item.name ?? "This item"} has changes that are not saved. Switching items discards them.`}
        confirmLabel="Discard"
        destructive
        onConfirm={() => {
          if (discardTarget) {
            setSelectedKey(discardTarget.key);
            setDraft(null);
          }
          setDiscardTarget(null);
        }}
      />
    </>
  );

  return { list, detail, layers, dialogs };
}

function Detail({
  entry,
  item,
  text,
  dirty,
  all,
  state,
  studio,
  writable,
  actions,
  onItem,
  onText,
  onSaved,
  onDuplicate,
  onSelectKey,
}: {
  entry: Entry;
  item: LibraryItem;
  text: string;
  dirty: boolean;
  all: readonly Entry[];
  state: StudioState;
  studio: Studio;
  writable: Writable;
  actions?: LibraryActions | undefined;
  onItem: (i: LibraryItem) => void;
  onText: (t: string) => void;
  onSaved: () => void;
  onDuplicate: () => void;
  onSelectKey: (k: string) => void;
}) {
  const [renaming, setRenaming] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState(false);
  const [newId, setNewId] = useState(entry.item.id);
  const isBuiltin = entry.layer === "builtin";
  const store = entry.layer === "bank" ? "bank" : entry.layer === "project" ? "project" : null;
  const disabled = isBuiltin || store === null || writable[store] !== null;
  const blocker =
    entry.layer === "project" && state.project
      ? deleteBlocker(
          state.project,
          entry.ref,
          all.filter((e) => e.ref === entry.ref && e.layer !== "project"),
        )
      : null;

  let jsonError: string | null = null;
  try {
    validateLibraryItem(text);
  } catch (e) {
    jsonError = e instanceof Error ? e.message : String(e);
  }

  const save = async () => {
    if (!store || jsonError) return;
    const parsed = JSON.parse(text) as LibraryItem;
    const ok = await studio.putItem(store, parsed);
    if (ok) onSaved();
  };

  const canDuplicate = writable.bank === null || writable.project === null;
  const canUse = entry.layer !== "project" && writable.project === null;
  const canAdd = Boolean(actions?.onAddToScene && canAddEntryToScene(item));

  return (
    <div className="flex h-full min-h-0 flex-col overflow-auto p-4" data-testid="library-detail">
      <div className="mb-3 flex flex-wrap items-start justify-between gap-2 border-b border-line pb-3">
        <div className="min-w-0">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-base font-medium text-fg">{item.name}</h2>
            <Badge>{KIND_LABEL[entry.kind][0]}</Badge>
            <Badge>{LAYER_LABEL[entry.layer]}</Badge>
            <span className="font-mono text-xs text-fg-muted">{entry.ref}</span>
          </div>
          {entry.layer === "project" && entry.item.origin && (
            <p className="mt-1 text-xs text-fg-muted" data-testid="library-origin">
              Copied from {LAYER_LABEL[entry.item.origin.layer]}:{" "}
              <span className="font-mono">{entry.item.origin.reference}</span>
            </p>
          )}
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {canAdd && (
            <Button
              size="sm"
              variant="primary"
              icon={<PackagePlus className="size-3.5" />}
              onClick={() => actions?.onAddToScene?.(item)}
            >
              Add to Scene
            </Button>
          )}
          <Button
            size="sm"
            variant="ghost"
            icon={<FolderInput className="size-3.5" />}
            disabled={!canUse}
            onClick={() => {
              if (entry.layer === "bank" || entry.layer === "builtin") {
                void studio.useItemInProject(entry.layer, entry.ref, entry.item).then((ok) => {
                  if (ok) onSelectKey(`project:${entry.ref}`);
                });
              }
            }}
          >
            Use in project
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<Copy className="size-3.5" />}
            disabled={!canDuplicate}
            onClick={onDuplicate}
          >
            Duplicate…
          </Button>
          {!disabled && (
            <>
              <Button
                size="sm"
                variant="primary"
                icon={<Save className="size-3.5" />}
                disabled={!dirty || jsonError !== null}
                onClick={() => void save()}
              >
                Save
              </Button>
              <Button
                size="sm"
                variant="ghost"
                icon={<Trash2 className="size-3.5" />}
                disabled={blocker !== null}
                title={blocker ?? "Delete item"}
                onClick={() => setConfirmDelete(true)}
              >
                Delete…
              </Button>
            </>
          )}
        </div>
      </div>

      {isBuiltin && (
        <Callout tone="info" title="Built-in items are read-only">
          Duplicate this item or use it in a project to customize its parameters.
        </Callout>
      )}
      {entry.stale && state.project && (
        <Callout tone="warning" title="Its source has changed">
          <div className="flex items-center justify-between gap-2">
            <span>The source item in a lower layer was updated since this copy was made.</span>
            <Button
              size="sm"
              icon={<RefreshCw className="size-3.5" />}
              onClick={() => void studio.updateCopy(entry.ref)}
            >
              Update copy
            </Button>
          </div>
        </Callout>
      )}

      {!disabled && renaming && store && (
        <div className="mb-3 flex items-center gap-2 rounded border border-line p-2">
          <Input
            aria-label="New id"
            value={newId}
            onChange={(e) => setNewId(e.target.value)}
            className="font-mono text-xs"
          />
          <Button
            size="sm"
            variant="primary"
            onClick={() =>
              void studio.renameItem(store, entry.ref, newId).then((ok) => {
                if (ok) {
                  setRenaming(false);
                  onSelectKey(`${store}:${entry.ref.split("/")[0]}/${newId}`);
                }
              })
            }
          >
            Rename
          </Button>
          <Button size="sm" variant="ghost" onClick={() => setRenaming(false)}>
            Cancel
          </Button>
        </div>
      )}

      <div className="mt-3 space-y-4">
        {entry.kind === "sensor" && item.sensor && (
          <SensorForm part={item.sensor} onChange={(sensor) => onItem({ ...item, sensor })} disabled={disabled} />
        )}
        {entry.kind === "lens" && item.lens && (
          <LensForm part={item.lens} onChange={(lens) => onItem({ ...item, lens })} disabled={disabled} />
        )}
        {entry.kind === "laser" && item.laser && (
          <LaserForm part={item.laser} onChange={(laser) => onItem({ ...item, laser })} disabled={disabled} />
        )}
        {entry.kind === "mount" && item.mount && (
          <MountForm part={item.mount} onChange={(mount) => onItem({ ...item, mount })} disabled={disabled} />
        )}
        {entry.kind === "camera" && item.camera && (
          <CameraTemplateForm
            part={item.camera}
            onChange={(camera) => onItem({ ...item, camera })}
            disabled={disabled}
          />
        )}
        {entry.kind === "target" && item.target && (
          <TargetLibraryForm
            part={item.target}
            name={item.name}
            onChange={(target) => onItem({ ...item, target })}
            disabled={disabled}
          />
        )}
        {entry.kind === "head" && (
          <HeadLibraryPreview
            item={item}
            project={state.project}
            onOpenDesigner={() => actions?.onOpenDesigner?.("head")}
          />
        )}
        {entry.kind === "rig" && (
          <RigLibraryPreview item={item} onOpenDesigner={() => actions?.onOpenDesigner?.("rig")} />
        )}
        {entry.kind === "procedure" && item.procedure && (
          <ProcedureEditor
            value={item.procedure}
            onChange={(procedure) => onItem({ ...item, procedure })}
            disabled={disabled}
            showIssues={false}
          />
        )}

        <Fold title="General & datasheet metadata" defaultOpen={false}>
          <div className="space-y-4">
            <GeneralForm item={item} onChange={onItem} disabled={disabled} />
            <SourceForm item={item} onChange={onItem} disabled={disabled} />
            {!disabled && (
              <div>
                <Button
                  size="sm"
                  variant="ghost"
                  onClick={() => {
                    setNewId(item.id);
                    setRenaming((r) => !r);
                  }}
                >
                  Rename id…
                </Button>
              </div>
            )}
          </div>
        </Fold>

        <Fold title="Raw JSON" summary={jsonError ? "invalid" : `${text.split("\n").length} lines`} defaultOpen={false}>
          {jsonError && (
            <Callout tone="error" title="Invalid component JSON">
              <span className="font-mono text-xs">{jsonError}</span>
            </Callout>
          )}
          <Textarea
            aria-label="JSON"
            value={text}
            readOnly={disabled}
            minRows={10}
            maxRows={24}
            className="font-mono text-xs"
            onValueChange={onText}
          />
        </Fold>
      </div>
      <ConfirmDialog
        open={confirmDelete}
        onOpenChange={setConfirmDelete}
        title={`Delete ${item.name}?`}
        description={`This removes ${entry.ref} from the ${LAYER_LABEL[entry.layer]} library.`}
        confirmLabel="Delete"
        destructive
        onConfirm={() => {
          if (store) void studio.deleteItem(store, entry.ref);
          setConfirmDelete(false);
        }}
      />
    </div>
  );
}
