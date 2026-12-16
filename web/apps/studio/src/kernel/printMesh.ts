/**
 * A ring grid as it is printed, codewords included, from the desktop app's `ring_print_mesh`
 * (`src-tauri/src/prints.rs`: `etendue_cli::prints`, the print the Blender render and the
 * detection use). The browser kernel draws the same rings with blank code bands (it has no
 * `ringgrid`, by design); in a plain browser that is what the studio shows.
 */

import type { TargetSpec } from "@etendue/wasm";
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState } from "react";

import { isTauri } from "../io/tauri";

/** etendue-synth's `TargetMesh`, as serde writes it. */
export interface PrintedMesh {
  positions: [number, number, number][];
  normals: [number, number, number][];
  triangles: [number, number, number][];
  dark: boolean[];
}

/** A mesh in the layout the kernel's `targetMesh` returns. */
export interface FlatMesh {
  positions: Float32Array;
  normals: Float32Array;
  indices: Uint32Array;
  dark: ArrayLike<number | boolean>;
}

/** `mesh` flattened as the kernel's `targetMesh` returns one. */
export function flatten(mesh: PrintedMesh): FlatMesh {
  return {
    positions: Float32Array.from(mesh.positions.flat()),
    normals: Float32Array.from(mesh.normals.flat()),
    indices: Uint32Array.from(mesh.triangles.flat()),
    dark: mesh.dark,
  };
}

/** Whether `target` is a ring grid board (the only kind the print differs for). */
export function isRingGrid(target: TargetSpec): boolean {
  return target.geometry.type === "board" && target.geometry.board.kind === "ringgrid";
}

/** What the print depends on: the board and the cover (its thickness widens the paper). */
function printKey(target: TargetSpec): string {
  return JSON.stringify([target.geometry, target.surface?.cover?.thickness_m ?? null]);
}

const cache = new Map<string, Promise<FlatMesh | null>>();

/** The printed mesh of `target` from the desktop app, or `null` (a browser, another target, a refusal). */
export function printedMesh(target: TargetSpec): Promise<FlatMesh | null> {
  if (!isTauri() || !isRingGrid(target)) return Promise.resolve(null);
  const key = printKey(target);
  let hit = cache.get(key);
  if (!hit) {
    hit = invoke<PrintedMesh | null>("ring_print_mesh", { target })
      .then((m) => (m && Array.isArray(m.triangles) ? flatten(m) : null))
      .catch(() => null);
    cache.set(key, hit);
  }
  return hit;
}

/** {@link printedMesh} as React state: `null` until (and unless) the desktop app answers. */
export function usePrintedMesh(target: TargetSpec): FlatMesh | null {
  const key = printKey(target);
  const [state, setState] = useState<{ key: string; mesh: FlatMesh | null } | null>(null);
  useEffect(() => {
    let alive = true;
    void printedMesh(target).then((mesh) => {
      if (alive) setState({ key, mesh });
    });
    return () => {
      alive = false;
    };
    // `key` is what the print depends on; a new but equal target needs no new request.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key]);
  return state?.key === key ? state.mesh : null;
}
