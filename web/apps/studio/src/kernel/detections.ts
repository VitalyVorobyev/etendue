/**
 * What the detector found in a rendered dataset's images: its `features.json` (etendue's
 * `detect`, calibration-rs's detector), read through the desktop app, as pixels per capture and
 * camera — for drawing over the dataset images.
 */

import { useEffect, useState } from "react";

import { isTauri } from "../io/tauri";
import { readText } from "./real";

/** Detected pixels by `capture/camera`. */
export type DetectedPoints = ReadonlyMap<string, readonly (readonly [number, number])[]>;

interface FeaturesFile {
  captures?: { id: string; views?: { camera: string; points?: { pixel?: [number, number] }[] }[] }[];
}

/** The detected pixels of a `features.json`'s text, by `capture/camera`. */
export function parseFeatures(text: string): DetectedPoints {
  const out = new Map<string, [number, number][]>();
  const doc = JSON.parse(text) as FeaturesFile;
  for (const capture of doc.captures ?? []) {
    for (const view of capture.views ?? []) {
      const pts = (view.points ?? []).flatMap((p) =>
        p.pixel && Number.isFinite(p.pixel[0]) && Number.isFinite(p.pixel[1]) ? [p.pixel] : [],
      );
      out.set(`${capture.id}/${view.camera}`, pts);
    }
  }
  return out;
}

/**
 * The detections of the dataset in `output`, read again for another `run` or `refresh` (a new
 * detection of the same images); `null` in a browser, before they load, or when there are none.
 */
export function useDetections(output: string | null, run: string | null, refresh: unknown): DetectedPoints | null {
  const [state, setState] = useState<{
    output: string;
    run: string | null;
    refresh: unknown;
    points: DetectedPoints | null;
  } | null>(null);
  useEffect(() => {
    if (!output || !isTauri()) return;
    let alive = true;
    readText(`${output}/features.json`)
      .then((text) => parseFeatures(text))
      .catch(() => null)
      .then((points) => {
        if (alive) setState({ output, run, refresh, points });
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [output, run, refresh]);
  return state && state.output === output && state.run === run && state.refresh === refresh ? state.points : null;
}
