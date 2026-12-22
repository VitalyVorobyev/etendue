import { useEffect, useState } from "react";

import { dataRoot } from "../../kernel/native";

/** The studio's own datasets folder, for a cell with no project to write to; null until known. */
export function useScratchFolder(wanted: boolean): string | null {
  const [folder, setFolder] = useState<string | null>(null);
  useEffect(() => {
    if (!wanted || folder !== null) return;
    let live = true;
    void dataRoot().then((root) => {
      if (live && root) setFolder(root.datasets.replace(/[\\/]+$/, ""));
    });
    return () => {
      live = false;
    };
  }, [wanted, folder]);
  return folder;
}
