/**
 * A mocked Tauri shell for the e2e suite: `window.__TAURI_INTERNALS__` is injected before the app
 * loads, so `invoke` reaches canned commands instead of Rust. The "filesystem" is the preview
 * server: the mocked `data_root` is `/repo`, and files under it are fetched from the served
 * repository, so absolute paths and URLs coincide. A picked project (`/proj`) and the bank
 * (`/bank`) live in sessionStorage, so they survive a reload.
 */

import type { Page } from "@playwright/test";

export async function installShell(page: Page): Promise<void> {
  await page.addInitScript(() => {
    const callbacks = new Map<number, (data: unknown) => void>();
    let next = 1;
    const w = window as unknown as Record<string, unknown>;
    w.__requests = [];
    w.__detects = [];
    w.__calibrations = [];
    // Event listeners the studio registers (`tauri://close-requested`), and whether the window
    // was destroyed: a test fires the event and checks.
    w.__listeners = {};
    w.__destroyed = false;
    w.__fire = (event: string) => {
      const id = (w.__listeners as Record<string, number>)[event];
      if (id !== undefined) callbacks.get(id)?.({ event, id: 0, payload: null });
    };
    w.__cancelled = false;
    // The Real workspace (P20e): what its commands were asked; a test sets `__twinReports` (by
    // dataset id), `__splitHalf` and `__files` (text files by path), and lets a twin finish with
    // `__finishTwin`.
    w.__real = [];
    w.__files = {};
    // The replays (P24e): each request; a test sets `__replayReport`, `__replayImages`.
    w.__replays = [];
    w.__replayFolders = [];
    // Each save dialog asked for (none is answered).
    w.__saveDialogs = [];
    // What `export_motion` and `check_project` were asked; a test may set `__projectCheck`.
    w.__exports = [];
    w.__checks = [];
    // A project folder the user "picks", and the user's bank, kept in sessionStorage so they
    // survive a reload.
    const PROJECT = "/proj";
    const BANK = "/bank";
    const disk = (): Record<string, string> =>
      JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>;
    const store = (files: Record<string, string>) => sessionStorage.setItem("fake-disk", JSON.stringify(files));
    const inProject = (path: string) => [PROJECT, BANK].some((dir) => path === dir || path.startsWith(`${dir}/`));
    w.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => undefined };
    w.__TAURI_INTERNALS__ = {
      transformCallback: (cb: (data: unknown) => void) => {
        const id = next++;
        callbacks.set(id, cb);
        return id;
      },
      unregisterCallback: (id: number) => callbacks.delete(id),
      convertFileSrc: (path: string) => path,
      metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
      invoke: async (cmd: string, args: Record<string, unknown>) => {
        switch (cmd) {
          case "data_root":
            return { root: "/repo", datasets: "/repo/target/studio" };
          case "pick":
            return args.directory ? [PROJECT] : [];
          case "write_text": {
            const files = disk();
            files[args.path as string] = args.text as string;
            store(files);
            return null;
          }
          case "remove_file": {
            const files = disk();
            const path = args.path as string;
            if (!inProject(path)) throw new Error(`${path}: not in a folder chosen in the studio`);
            if (!(path in files)) throw new Error(`${path}: not a file`);
            delete files[path];
            store(files);
            return null;
          }
          case "open_bank": {
            const files = disk();
            const path = `${BANK}/etendue-bank.json`;
            files[path] ??= `${JSON.stringify({ version: 1, name: "My bank" }, null, 2)}\n`;
            store(files);
            return [BANK, JSON.parse(files[path]) as unknown];
          }
          case "open_project": {
            const text = disk()[`${args.dir as string}/etendue-project.json`];
            if (text === undefined) throw new Error(`${args.dir as string}: no etendue-project.json`);
            return JSON.parse(text) as unknown;
          }
          case "path_exists": {
            if (inProject(args.path as string)) return (args.path as string) in disk();
            // The preview server answers a missing file with the app's page: no file is HTML.
            const res = await fetch(args.path as string, { method: "HEAD" });
            return res.ok && !(res.headers.get("content-type") ?? "").includes("text/html");
          }
          case "read_text": {
            const kept = (w.__files as Record<string, string>)[args.path as string];
            if (kept !== undefined) return kept;
            if (inProject(args.path as string)) {
              const text = disk()[args.path as string];
              if (text === undefined) throw new Error(`${args.path as string}: not found`);
              return text;
            }
            const res = await fetch(args.path as string);
            if (!res.ok) throw new Error(`${args.path as string}: not found`);
            return res.text();
          }
          case "list_dir": {
            if (inProject(args.path as string)) {
              const dir = `${(args.path as string).replace(/\/+$/, "")}/`;
              return Object.keys(disk())
                .filter((p) => p.startsWith(dir) && !p.slice(dir.length).includes("/"))
                .map((p) => p.slice(dir.length))
                .sort();
            }
            const res = await fetch(`${args.path as string}/.index.json`);
            return res.ok ? ((await res.json()) as string[]) : [];
          }
          case "blender_status":
            return { found: true, exe: "/Applications/Blender.app", version: "5.2.2", pin: "5.2", message: null };
          case "cancel_run":
            w.__cancelled = true;
            (w.__cancelTwin as (() => void) | undefined)?.();
            (w.__cancelReplay as (() => void) | undefined)?.();
            return true;
          case "real_datasets":
            return [
              { id: "DS8", found: true },
              { id: "kuka_1", found: true },
              { id: "private_rig", found: false },
            ];
          case "real_kept":
            return w.__keptReal ?? [];
          case "real_kept_split_half":
            return w.__splitHalf ?? null;
          case "pick_real":
            return args.export ? "/data/kuka_1/vcal/calibration.json" : "/data/my_cell";
          case "real_calibrate": {
            (w.__real as unknown[]).push({ cmd, dataset: args.dataset, export: args.export });
            const channel = (args.onProgress as { id: number }).id;
            callbacks.get(channel)?.({ index: 0, message: { kind: "step", stage: "detect", done: 3, total: 30 } });
            const id = (args.dataset as string).split("/").at(-1);
            return {
              kind: "ok",
              run: `/repo/target/studio/real/${id}/real`,
              dataset: id,
              topology: "single_cam_handeye",
              usable_views: 30,
              total_views: 30,
              imported: args.export != null,
            };
          }
          case "real_twin": {
            (w.__real as unknown[]).push({ cmd, run: args.run, trials: args.trials, seed: args.seed });
            const channel = (args.onProgress as { id: number }).id;
            callbacks.get(channel)?.({ index: 0, message: { kind: "step", stage: "calibrate", done: 4, total: 20 } });
            // The twin lasts until the test finishes it (`__finishTwin`) or cancels it.
            const finished = await new Promise<boolean>((resolve) => {
              w.__finishTwin = () => resolve(true);
              w.__cancelTwin = () => resolve(false);
            });
            if (!finished) return { kind: "cancelled" };
            const id = (args.run as string).split("/").at(-2)!;
            const report = (w.__twinReports as Record<string, object> | undefined)?.[id];
            return report ? { kind: "ok", ...report } : { kind: "failed", message: `no twin of ${id}` };
          }
          case "real_replay": {
            // A replay (P24e): what it was asked, a render step and a log line, then it lasts until
            // the test finishes it (`__finishReplay`, with `__replayReport`) or cancels it.
            (w.__replays as unknown[]).push(args.request);
            const channel = (args.onProgress as { id: number }).id;
            callbacks.get(channel)?.({ index: 0, message: { kind: "step", stage: "render", done: 3, total: 16 } });
            callbacks.get(channel)?.({
              index: 1,
              message: { kind: "log", line: "etendue: rendered exr/cam0/0002.exr" },
            });
            const finished = await new Promise<boolean>((resolve) => {
              w.__finishReplay = () => resolve(true);
              w.__cancelReplay = () => resolve(false);
            });
            if (!finished) return { kind: "cancelled" };
            const request = args.request as { run: string; name: string };
            const folder = `${request.run.replace(/\/real$/, "")}/replays/${request.name}`;
            return { kind: "ok", folder, report: w.__replayReport };
          }
          case "save_dialog":
            (w.__saveDialogs as unknown[]).push(args);
            return null;
          case "real_replay_images":
            (w.__replayFolders as unknown[]).push(args.folder);
            return w.__replayImages ?? [];
          case "real_split_half": {
            (w.__real as unknown[]).push({ cmd, run: args.run, random: args.random, seed: args.seed });
            const channel = (args.onProgress as { id: number }).id;
            callbacks.get(channel)?.({ index: 0, message: { kind: "step", stage: "calibrate", done: 2, total: 21 } });
            return { kind: "ok", ...(w.__splitHalf as object) };
          }
          case "calibrate_dataset": {
            (w.__calibrations as unknown[]).push({ dir: args.dir, options: args.options, keep: args.keep });
            const channel = (args.onProgress as { id: number }).id;
            callbacks.get(channel)?.({ index: 0, message: { kind: "step", stage: "calibrate", done: 0, total: 1 } });
            // The native report on closed_loop_ur5e's exact observations (global setup), or,
            // over several trials, a real run with noise (NOISY_RUN).
            const trials = (args.options as { trials?: number }).trials ?? 1;
            return { kind: "ok", ...((trials > 1 ? w.__noisyRun : w.__calibrationRun) as object) };
          }
          case "calibration_runs": {
            // Every run calibrated so far, kept where the studio asked.
            const kept = (w.__calibrations as { dir: string; options: object; keep: string }[]).filter((c) =>
              c.keep.startsWith(`${args.folder as string}/`),
            );
            const runs = kept
              .map((c) => ({
                name: c.keep.split("/").at(-1),
                config: { version: 1, dataset: c.dir, options: c.options },
                run: w.__calibrationRun,
              }))
              .sort((a, b) => (a.name! < b.name! ? -1 : 1));
            return { runs, unreadable: [] };
          }
          case "generate_dataset": {
            (w.__requests as unknown[]).push(args.request);
            const channel = (args.onProgress as { id: number }).id;
            const send = (index: number, message: unknown) => callbacks.get(channel)?.({ index, message });
            send(0, { kind: "step", stage: "render", done: 1, total: 2 });
            send(1, { kind: "log", line: "etendue: rendered exr/cam_left/cap_000.exr" });
            // The run lasts until the test lets it finish (`__finishRun`), not for a set time.
            await new Promise((resolve) => {
              w.__finishRun = resolve;
            });
            // A test may make the run end otherwise (`__runOutcome`).
            if (w.__runOutcome) return w.__runOutcome;
            const request = args.request as { output: string };
            return {
              kind: "ok",
              output: request.output,
              gt: { captures: 20, views: 40, visible: 2160, points: 54 },
              render: { images: 40, cameras: ["cam_left", "cam_right"] },
              detection: [
                {
                  camera: "cam_left",
                  views: 20,
                  ok: 20,
                  no_board: 0,
                  partial: 0,
                  ambiguous: 0,
                  undecoded: 0,
                  points: 1080,
                  visible: 1080,
                  matched: 1080,
                  mislabelled: 0,
                  unmatched: 0,
                  off_board: 0,
                  bias_x_px: 0.03,
                  bias_y_px: -0.04,
                  bias_px: 0.05,
                  std_px: 0.0071,
                  median_px: 0.0498,
                  p95_px: 0.0611,
                  rms_px: 0.0505,
                  max_px: 0.1417,
                },
              ],
              detector: "calibration-rs 1.4.0",
            };
          }
          case "detect_dataset": {
            (w.__detects as unknown[]).push(args.request);
            const request = args.request as { output: string; ringgridPhotometric?: boolean };
            // The photometric centres of this shell are twice as close to the truth.
            const k = request.ringgridPhotometric ? 0.5 : 1;
            return {
              kind: "ok",
              output: request.output,
              detector: `calibration-rs 1.4.0 (ring grid, ${request.ringgridPhotometric ? "photometric" : "ellipse"} centres)`,
              detection: [
                {
                  camera: "cam_left",
                  views: 20,
                  ok: 20,
                  no_board: 0,
                  partial: 0,
                  ambiguous: 0,
                  undecoded: 0,
                  points: 1000,
                  visible: 1000,
                  matched: 1000,
                  mislabelled: 0,
                  unmatched: 0,
                  off_board: 0,
                  bias_x_px: 0.06 * k,
                  bias_y_px: -0.08 * k,
                  bias_px: 0.1 * k,
                  std_px: 0.02 * k,
                  median_px: 0.1 * k,
                  p95_px: 0.13 * k,
                  rms_px: 0.102 * k,
                  max_px: 0.2 * k,
                },
              ],
            };
          }
          case "default_detector": {
            const geometry = args.target as { type: string; board?: { kind: string }; target?: { kind: string } };
            const kind = geometry.board?.kind ?? geometry.target?.kind ?? "chessboard";
            return {
              kind,
              settings:
                kind === "ringgrid"
                  ? { ringgrid: { center_method: "ellipse" } }
                  : { chess_corners: { refiner: { saddle_point: {} } } },
              cornersOnly: false,
              thresholds: { chess: 15, radon: 0.28 },
            };
          }
          case "dataset_index": {
            // A rendered dataset (`src-tauri/src/datasets.rs`): a test sets `__datasetIndex`, and
            // `__captureMarks` by capture id.
            // `__datasetIndexes` by folder, for more than one.
            const indexes = (w.__datasetIndexes ?? {}) as Record<string, unknown>;
            const one = w.__datasetIndex as { output: string } | undefined;
            const index = indexes[args.dir as string] ?? (one?.output === args.dir ? one : undefined);
            if (!index) throw new Error(`${args.dir as string}: not a dataset`);
            return index;
          }
          case "dataset_capture": {
            const marks = (w.__captureMarks as Record<string, unknown> | undefined)?.[args.capture as string];
            if (!marks) throw new Error(`no capture ${args.capture as string}`);
            return marks;
          }
          case "cell_results":
            return [];
          case "discover_local_projects":
            return [
              {
                name: "etendue examples",
                path: "/repo/examples",
                source: "examples",
                cells: 8,
              },
              {
                name: "Ring lights",
                path: "/repo/local/projects/rings",
                source: "local",
                cells: 2,
                goal: "Which ring light suits a covered board.",
              },
            ];
          case "export_motion": {
            const request = args.request as { folder: string; robot: string | null };
            (w.__exports as unknown[]).push(request);
            const robot = request.robot ?? "ur5e";
            return [
              `48 capture(s) of \`${robot}\` → ${request.folder}/captures.csv`,
              `5000 sample(s) of \`${robot}\` → ${request.folder}/trajectory.csv`,
              `motion report (50.00 s, 0 warning(s)) → ${request.folder}/motion_report.json`,
              `resolved scenario → ${request.folder}/scenario_resolved.json`,
            ];
          }
          case "check_project":
            (w.__checks as unknown[]).push(args.dir);
            return (
              w.__projectCheck ?? {
                summary: {
                  name: "etendue examples",
                  cells: 9,
                  library: { cameras: 3, lenses: 4 },
                  robots: 0,
                  notes: [],
                },
                problems: [],
              }
            );
          case "imported_items":
            return [];
          // calib-light (ADR 0014): a test sets `__calibLight` (the status `calib_light_status`
          // reports; not found by default) and `__calibLightStart` (what a start answers), and
          // `__score` (an answer of `calib_light_score`) or `__scoreError`; requests are kept in
          // `__scores`.
          case "calib_light_status":
          case "calib_light_stop":
            return (
              w.__calibLight ?? {
                state: "not_found",
                tried: ["/usr/local/bin/calib-light-server"],
                message: "calib-light-server was not found",
              }
            );
          case "calib_light_start":
            w.__calibLight = w.__calibLightStart ?? w.__calibLight;
            return w.__calibLight ?? { state: "not_found", tried: [], message: "calib-light-server was not found" };
          case "calib_light_score":
            ((w.__scores ??= []) as unknown[]).push(args.request);
            if (w.__scoreError) throw new Error(w.__scoreError as string);
            return w.__score;
          case "plugin:event|listen":
            (w.__listeners as Record<string, number>)[args.event as string] = args.handler as number;
            return args.handler;
          case "plugin:window|destroy":
            w.__destroyed = true;
            return null;
          default:
            return null;
        }
      },
    };
  });
}
