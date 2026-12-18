/**
 * The Blender the desktop app would render with, for the scene `origin` (its folder may pin
 * one): looked up once per scene, `null` until the shell answers, or when it cannot.
 */

import { useEffect, useState } from "react";

import { parentDir } from "../../io/tauri";
import { type BlenderStatus, blenderStatus } from "../../kernel/native";

export function useBlenderStatus(origin: string | null, enabled = true): BlenderStatus | null {
  const [found, setFound] = useState<{ origin: string | null; status: BlenderStatus | null } | null>(null);
  useEffect(() => {
    if (!enabled) return;
    let live = true;
    void blenderStatus(origin === null ? null : parentDir(origin))
      .catch(() => null)
      .then((status) => live && setFound({ origin, status }));
    return () => {
      live = false;
    };
  }, [origin, enabled]);
  return found !== null && found.origin === origin ? found.status : null;
}
