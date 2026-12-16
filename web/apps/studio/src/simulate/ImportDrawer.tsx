/**
 * Persistent desktop import manager (`ImportDrawer`) for private calibration datasets
 * (`dataset.toml` / `dataset.json`), `calibration-rs` exports/projects, and scenes (`scene.json`).
 */

import { Badge, Button, Callout } from "@vitavision/ui";
import { FileUp, FolderInput, Play, Trash2 } from "lucide-react";
import { useCallback, useEffect, useState } from "react";

import { isTauri } from "../io/tauri";
import { type ImportedItem, importedItems, pickAnyImport, removeImported } from "../kernel/real";

const KIND_BADGE: Record<ImportedItem["kind"], string> = {
  dataset: "Dataset",
  calibration_export: "Export",
  scene: "Scene",
  project: "Project",
};

export function useImportedList(refreshKey = 0) {
  const native = isTauri();
  const [items, setItems] = useState<ImportedItem[]>([]);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(() => {
    if (!native) return;
    void importedItems()
      .then((list) => {
        // An imported project is opened from the Projects workspace, not calibrated from here.
        setItems(Array.isArray(list) ? list.filter((item) => item.kind !== "project") : []);
        setError(null);
      })
      .catch((e) => setError(e instanceof Error ? e.message : String(e)));
  }, [native]);

  useEffect(() => {
    reload();
  }, [reload, refreshKey]);

  const pickFile = async (onImported?: (item: ImportedItem) => void) => {
    if (!native) return;
    try {
      const picked = await pickAnyImport("Import dataset, calibration export, or scene", false);
      if (picked) {
        reload();
        onImported?.(picked);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const pickFolder = async (onImported?: (item: ImportedItem) => void) => {
    if (!native) return;
    try {
      const picked = await pickAnyImport("Import dataset or calibration project folder", true);
      if (picked) {
        reload();
        onImported?.(picked);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const remove = async (path: string) => {
    if (!native) return;
    try {
      await removeImported(path);
      reload();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  return { native, items, error, reload, pickFile, pickFolder, remove };
}

export function ImportDrawer({
  items,
  error,
  onPickFile,
  onPickFolder,
  onOpenItem,
  onRemoveItem,
}: {
  items: readonly ImportedItem[];
  error: string | null;
  onPickFile: () => void;
  onPickFolder: () => void;
  onOpenItem: (item: ImportedItem) => void;
  onRemoveItem: (path: string) => void;
}) {
  if (!isTauri()) {
    return (
      <div className="border-b border-line bg-surface-raised/20 p-3 text-xs text-fg-muted" data-testid="import-drawer">
        <p className="font-medium text-fg">Desktop private datasets</p>
        <p className="mt-1">
          In the browser, drag &amp; drop <span className="font-mono">scene.json</span> files to inspect scenes. Open
          the desktop app to import local datasets and calibration-rs exports persistently.
        </p>
      </div>
    );
  }

  return (
    <div className="space-y-2 border-b border-line bg-surface-raised/20 p-3" data-testid="import-drawer">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-xs font-medium text-fg">Imported datasets &amp; scenes</span>
        <div className="flex gap-1">
          <Button size="sm" variant="primary" icon={<FileUp className="size-3.5" />} onClick={onPickFile}>
            Import file…
          </Button>
          <Button size="sm" variant="ghost" icon={<FolderInput className="size-3.5" />} onClick={onPickFolder}>
            Folder…
          </Button>
        </div>
      </div>
      {error && (
        <Callout tone="error" title="Import failed">
          <span className="font-mono text-xs">{error}</span>
        </Callout>
      )}
      {items.length > 0 && (
        <ul className="max-h-36 space-y-1 overflow-auto">
          {items.map((item) => (
            <li
              key={item.path}
              className="flex items-center gap-2 rounded border border-line bg-surface px-2 py-1 text-xs"
            >
              <Badge>{KIND_BADGE[item.kind]}</Badge>
              <span className="min-w-0 flex-1 truncate font-medium text-fg" title={item.path}>
                {item.name}
              </span>
              <Button
                size="sm"
                variant="ghost"
                icon={<Play className="size-3" />}
                aria-label={`Use ${item.name}`}
                onClick={() => onOpenItem(item)}
              >
                Use
              </Button>
              <Button
                size="sm"
                variant="ghost"
                icon={<Trash2 className="size-3" />}
                aria-label={`Remove ${item.name}`}
                onClick={() => onRemoveItem(item.path)}
              />
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
