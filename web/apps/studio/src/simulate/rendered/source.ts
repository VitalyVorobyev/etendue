/**
 * A rendered dataset as the camera wall reads it through the desktop shell: its index once, and
 * each capture's marks when a tile first shows the capture. Its own store, so a capture that
 * arrives re-renders the tiles that draw it and nothing else.
 */

import { useEffect, useMemo, useSyncExternalStore } from "react";

import { type CaptureMarks, type DatasetIndex, datasetCapture, datasetIndex } from "../../kernel/renderedDataset";
import type { Dataset } from "../../kernel/native";

type Slot = { marks: CaptureMarks } | { error: string } | "loading";

export class RenderedSource {
  readonly output: string;
  /** The reading it is (a dataset regenerated in the same folder is another). */
  readonly run: string;
  #index: DatasetIndex | null = null;
  #error: string | null = null;
  readonly #captures = new Map<string, Slot>();
  readonly #listeners = new Set<() => void>();
  readonly #ready: Promise<void>;
  #version = 0;

  constructor(output: string, run: string, read: (dir: string) => Promise<DatasetIndex> = datasetIndex) {
    this.output = output;
    this.run = run;
    this.#ready = read(output)
      .then((index) => {
        this.#index = index;
      })
      .catch((e: unknown) => {
        this.#error = e instanceof Error ? e.message : String(e);
      })
      .finally(() => this.#changed());
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  /** Changes with every answer: a snapshot for `useSyncExternalStore`. */
  readonly version = (): number => this.#version;

  #changed(): void {
    this.#version++;
    for (const l of this.#listeners) l();
  }

  /** The index, once read. */
  index(): DatasetIndex | null {
    return this.#index;
  }

  /** Why the index did not read. */
  error(): string | null {
    return this.#error;
  }

  /** Capture `id`'s marks if they are in, else `null`. */
  peek(id: string): CaptureMarks | null {
    const slot = this.#captures.get(id);
    return slot !== undefined && slot !== "loading" && "marks" in slot ? slot.marks : null;
  }

  /** Why capture `id`'s marks did not read, if they did not. */
  captureError(id: string): string | null {
    const slot = this.#captures.get(id);
    return slot !== undefined && slot !== "loading" && "error" in slot ? slot.error : null;
  }

  /** The index and capture `id`'s marks, read (or failed) when it resolves. */
  async read(id: string): Promise<void> {
    await Promise.all([this.#ready, this.request(id)]);
  }

  /** Ask for capture `id`'s marks (once). */
  async request(id: string): Promise<void> {
    if (this.#captures.has(id)) return;
    this.#captures.set(id, "loading");
    await datasetCapture(this.output, id)
      .then((marks) => this.#captures.set(id, { marks }))
      .catch((e: unknown) => this.#captures.set(id, { error: e instanceof Error ? e.message : String(e) }))
      .finally(() => this.#changed());
  }
}

/**
 * A source for `dataset`'s images, read again for every new dataset record: a new render, or a
 * new detection of the same images (which keeps the run, and so the images' URLs).
 */
export function useRenderedSource(dataset: Dataset | null): RenderedSource | null {
  return useMemo(() => (dataset?.render ? new RenderedSource(dataset.output, dataset.run) : null), [dataset]);
}

/** The index of `source`, re-rendering when it arrives. */
export function useRenderedIndex(source: RenderedSource | null): { index: DatasetIndex | null; error: string | null } {
  useSyncExternalStore(source?.subscribe ?? noSubscribe, source?.version ?? zero, source?.version ?? zero);
  return { index: source?.index() ?? null, error: source?.error() ?? null };
}

/** Capture `id`'s marks of `source`, asked for when first shown. */
export function useCaptureMarks(source: RenderedSource | null, id: string | null): CaptureMarks | null {
  useSyncExternalStore(source?.subscribe ?? noSubscribe, source?.version ?? zero, source?.version ?? zero);
  useEffect(() => {
    if (source && id !== null) void source.request(id);
  }, [source, id]);
  return source && id !== null ? source.peek(id) : null;
}

const noSubscribe = (): (() => void) => () => undefined;
const zero = (): number => 0;
