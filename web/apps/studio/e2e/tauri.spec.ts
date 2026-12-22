/**
 * The studio in its Tauri shell, against a mocked shell (`./shell`).
 *
 * The native pipeline itself is tested in Rust (`src-tauri`, `cargo test`); this checks the
 * wiring: what the Dataset panel sends, and how it shows progress and results.
 */

import { readFileSync } from "node:fs";

import { expect, test } from "@playwright/test";

import { CALIBRATION, ROOT } from "./global-setup";
import { installShell } from "./shell";

/**
 * A real run of `etendue calibrate` over 3 trials with noise, trimmed to the residuals of 4
 * captures (both cameras) and as many errors per trial; otherwise as the CLI wrote it:
 *
 *     etendue gt examples/closed_loop_ur5e/scene.json examples/closed_loop_ur5e/scenario.json -o ds
 *     echo '{"pixel_sigma_px": 0.5, "seed": 1}' > n.json
 *     etendue calibrate ds --noise n.json --trials 3 -o run.json
 */
const NOISY_RUN = new URL("./fixtures/calibration_noise_3_trials.json", import.meta.url);

test("generates a dataset through the native pipeline", async ({ page }) => {
  test.slow();
  await installShell(page);
  const run = JSON.parse(readFileSync(`${ROOT}${CALIBRATION}`, "utf8")) as object;
  await page.addInitScript((r) => {
    (window as unknown as { __calibrationRun: object }).__calibrationRun = r;
  }, run);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await expect(page.getByRole("menuitem", { name: "Open scene…" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Import tool poses…" })).toBeEnabled();
  await page.keyboard.press("Escape");

  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  const panel = page.getByTestId("dataset-panel");
  // The Blender found is a dot and its version in the Dataset fold's header line.
  const blender = page.getByTestId("simulate-fold-dataset").getByTestId("blender-status");
  await expect(blender).toContainText("Blender 5.2.2");
  await expect(blender).not.toContainText("pinned");
  // Examples of the checkout write into target/, never into examples/.
  await expect(panel.getByRole("textbox", { name: "Output folder" })).toHaveValue(
    "/repo/target/studio/closed_loop_ur5e",
  );
  await expect(panel.getByRole("textbox", { name: /Sensor model/ })).toHaveValue(
    "/repo/examples/closed_loop_ur5e/sensor_linear.json",
  );

  await panel.getByRole("button", { name: "Generate" }).click();
  await expect(panel.getByRole("progressbar", { name: "Dataset generation" })).toBeVisible();
  await expect(panel.getByText("Rendering: 1 of 2")).toBeVisible();
  await expect(panel.getByTestId("dataset-log")).toContainText("etendue: rendered exr/cam_left/cap_000.exr");
  await expect(panel.getByRole("button", { name: "Cancel" })).toBeVisible();
  // The run outlives the panel: away and back, it still shows, and cannot start twice.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Scene", exact: true })
    .click();
  await page.getByRole("button", { name: "Camera Views" }).click();
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await expect(page.getByTestId("dataset-panel").getByRole("button", { name: "Cancel" })).toBeVisible();
  await expect(page.getByTestId("dataset-panel").getByRole("button", { name: "Generate" })).toBeDisabled();
  await page.evaluate(() => (window as unknown as { __finishRun: () => void }).__finishRun());

  const result = panel.getByTestId("dataset-result");
  await expect(result).toContainText("20 captures, 40 views, 2160 visible points");
  await expect(result.getByRole("cell", { name: "0.0505 px" })).toBeVisible();

  const requests = await page.evaluate(
    () => (window as unknown as { __requests: Record<string, unknown>[] }).__requests,
  );
  expect(requests).toHaveLength(1);
  const request = requests[0]!;
  expect(request).toMatchObject({
    origin: "/repo/examples/closed_loop_ur5e/scene.json",
    output: "/repo/target/studio/closed_loop_ur5e",
    render: true,
    samples: 16,
    supersample: 4,
    sensor: "/repo/examples/closed_loop_ur5e/sensor_linear.json",
    cameras: [],
  });
  expect((request.scenario as { steps: unknown[] }).steps).toHaveLength(48);
  // The scene goes as the studio holds it (edits included), not as a path.
  expect((request.scene as { cameras: unknown[] }).cameras).toHaveLength(2);

  // Calibrated natively (the shell's answer is `etendue calibrate`'s real report): the rows
  // against the gate, the residuals and their histogram.
  const calibrate = page.getByTestId("calibrate-panel");
  await calibrate.getByRole("radio", { name: "With noise" }).click();
  await expect(calibrate.getByTestId("noise-form")).toBeVisible();
  await calibrate.getByRole("radio", { name: "Exact" }).click();
  await calibrate.getByRole("button", { name: "Calibrate" }).click();
  const outcome = page.getByTestId("calibration-result");
  await expect(outcome).toContainText("Closed-loop check: PASS");
  await expect(outcome).toContainText("rig hand-eye");
  await expect(outcome.getByRole("cell", { name: "hand-eye rotation deg" })).toBeVisible();
  await expect(outcome.getByRole("img", { name: "Reprojection errors" })).toBeVisible();
  const calibrations = await page.evaluate(
    () => (window as unknown as { __calibrations: Record<string, unknown>[] }).__calibrations,
  );
  expect(calibrations).toEqual([
    {
      dir: "/repo/target/studio/closed_loop_ur5e",
      options: {},
      keep: expect.stringMatching(
        /^\/repo\/target\/studio\/closed_loop_ur5e\/runs\/closed_loop_ur5e-\d{8}-\d{6}-exact$/,
      ),
    },
  ]);
  // The run is kept beside the dataset (no project is open for writing) and listed.
  const kept = calibrate.getByTestId("kept-runs");
  await expect(kept.getByRole("row")).toHaveCount(2);
  await expect(kept).toContainText("exact");
  await expect(kept).toContainText("shown");

  // The 3-D view draws the estimate (both cameras and the board) over the truth, exaggerated.
  await expect(page.getByTestId("viewport")).toHaveAttribute("data-estimate", "2");
  const scale = outcome.getByTestId("estimate-scale");
  await expect(scale.getByRole("radio", { name: "×100", exact: true })).toBeChecked();
  await scale.getByRole("radio", { name: "×1000" }).click();
  await expect(scale.getByRole("radio", { name: "×1000" })).toBeChecked();

  // At a capture, the camera view shows the calibration's residuals there…
  await page
    .getByRole("button", { name: /capture/i })
    .nth(2)
    .click();
  const observations = page.getByTestId("observations");
  const view = observations.getByTestId("camera-view-cam_left");
  await expect(view).toHaveAttribute("data-residuals", /^[1-9]\d*$/);
  await expect(view).not.toHaveAttribute("data-observed");
  // …or what the calibration observes (the controls panel's View fold): every corner exactly…
  await page.getByTestId("simulate-fold-view").getByRole("radio", { name: "Observations" }).click();
  await expect(view).toHaveAttribute("data-observed", /^[1-9]\d*$/);
  await expect(view).not.toHaveAttribute("data-residuals");
  const exact = Number(await view.getAttribute("data-observed"));
  // …or, with noise, fewer of them once half are dropped.
  await calibrate.getByRole("radio", { name: "With noise" }).click();
  const dropouts = calibrate.getByTestId("noise-form").getByRole("spinbutton", { name: "Dropouts" });
  await dropouts.fill("50");
  await dropouts.press("Enter");
  await expect
    .poll(async () => Number(await view.getAttribute("data-observed")), { timeout: 10_000 })
    .toBeLessThan(0.8 * exact);

  // A second run, with that noise, is kept too; the first can be shown again.
  await calibrate.getByRole("button", { name: "Calibrate" }).click();
  await expect(kept.getByRole("row")).toHaveCount(3);
  await expect(kept.getByRole("row").nth(1)).toContainText("50 % dropped, seed 1");
  await expect(kept.getByRole("row").nth(1)).toContainText("shown");
  await kept.getByRole("row").nth(2).getByRole("button", { name: "Show" }).click();
  await expect(kept.getByRole("row").nth(2)).toContainText("shown");
  await expect(outcome).toContainText(/closed_loop_ur5e-\d{8}-\d{6}-exact/);
});

test("a calibration with noise over trials shows its parameters, residuals per view and verdict", async ({ page }) => {
  await installShell(page);
  const exact = JSON.parse(readFileSync(`${ROOT}${CALIBRATION}`, "utf8")) as object;
  const noisy = JSON.parse(readFileSync(NOISY_RUN, "utf8")) as {
    param_stats: { label: string }[];
    reports: { residuals: { features: { capture: string; camera: string }[] } }[];
  };
  await page.addInitScript(
    ([e, n]) => {
      const w = window as unknown as { __calibrationRun: object; __noisyRun: object };
      w.__calibrationRun = e;
      w.__noisyRun = n;
    },
    [exact, noisy] as const,
  );
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByTestId("dataset-panel").getByRole("button", { name: "Generate" }).click();
  await expect(page.getByTestId("dataset-panel").getByRole("button", { name: "Cancel" })).toBeVisible();
  await page.evaluate(() => (window as unknown as { __finishRun: () => void }).__finishRun());
  await expect(page.getByTestId("dataset-result")).toBeVisible();

  // With noise, over 3 trials.
  const calibrate = page.getByTestId("calibrate-panel");
  await calibrate.getByRole("radio", { name: "With noise" }).click();
  const trials = calibrate.getByTestId("noise-form").getByRole("spinbutton", { name: "Trials" });
  await trials.fill("3");
  await trials.press("Enter");
  await calibrate.getByRole("button", { name: "Calibrate" }).click();
  const outcome = page.getByTestId("calibration-result");
  await expect(outcome).toContainText("Closed-loop limits for reference");
  // calibration-rs's own verdict on the first trial.
  await expect(outcome.getByTestId("quality-verdict").first()).toHaveAttribute("data-verdict", "warn");
  const calibrations = await page.evaluate(
    () => (window as unknown as { __calibrations: { options: { trials?: number } }[] }).__calibrations,
  );
  expect(calibrations.at(-1)!.options.trials).toBe(3);

  // The parameters over the trials: every one of param_stats, the ratio to the predicted σ tinted
  // where it is far from 1, and a histogram of the chosen one.
  await outcome.getByRole("tab", { name: "Parameters" }).click();
  const params = outcome.getByTestId("param-stats");
  await expect(params.getByRole("row")).toHaveCount(noisy.param_stats.length + 1);
  await expect(params.getByRole("cell", { name: "cam_left fx", exact: true })).toBeVisible();
  await expect(params.getByRole("cell", { name: "hand-eye tz", exact: true })).toBeVisible();
  await expect(params.locator("[data-agreement=high]").first()).toBeVisible();
  await expect(params.getByTestId("fixed-params")).toContainText("cam_left k3");
  await expect(params.getByTestId("param-histogram")).toHaveAttribute("data-param", "cam_left fx");
  await params.getByRole("row", { name: /cam_right k1/ }).click();
  await expect(params.getByTestId("param-histogram")).toHaveAttribute("data-param", "cam_right k1");
  await expect(params.getByRole("img", { name: "cam_right k1 over trials" })).toBeVisible();

  // The residuals per view: one row per view of the first trial, and choosing one shows it in the
  // camera view with its residuals.
  await outcome.getByRole("tab", { name: "Per view" }).click();
  const views = outcome.getByTestId("residual-views");
  const features = noisy.reports[0]!.residuals.features;
  const count = new Set(features.map((f) => `${f.capture}/${f.camera}`)).size;
  await expect(views.getByRole("row")).toHaveCount(count + 1);
  // Sorted by RMS, worst first.
  await views.getByRole("button", { name: "RMS px" }).click();
  await expect(views.getByRole("columnheader", { name: "RMS px" })).toHaveAttribute("aria-sort", "descending");
  const pick = features.find((f) => f.camera === "cam_right")!;
  const row = views.getByRole("row").filter({ hasText: pick.capture }).filter({ hasText: "cam_right" });
  await row.click();
  await expect(row).toHaveAttribute("aria-current", /.+/);
  const view = page.getByTestId("observations").getByTestId("camera-view-cam_right");
  const points = features.filter((f) => f.capture === pick.capture && f.camera === "cam_right").length;
  await expect(view).toHaveAttribute("data-residuals", String(points));
  await expect(view.getByTestId("residuals-cam_right")).toBeVisible();
  await views.getByRole("radio", { name: "×100", exact: true }).click();
  await expect(page.getByTestId("simulate-panel").getByTestId("camera-wall-hint")).toContainText("the residual ×100");

  // The procedure and its stages, and calibration-rs's checks.
  await outcome.getByRole("tab", { name: "Solver" }).click();
  await expect(outcome.getByTestId("stages")).toContainText("auto_rig");
  await expect(outcome.getByTestId("stages").getByRole("cell", { name: "rig_handeye" })).toBeVisible();
  await expect(outcome.getByTestId("quality")).toContainText("over 3 trials: 3 warn");
  await expect(outcome.getByTestId("quality-checks")).toContainText("Image coverage");
});

test("a calibration runs a library procedure, edited, by value", async ({ page }) => {
  await installShell(page);
  const run = JSON.parse(readFileSync(`${ROOT}${CALIBRATION}`, "utf8")) as object;
  await page.addInitScript((r) => {
    (window as unknown as { __calibrationRun: object }).__calibrationRun = r;
  }, run);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByTestId("dataset-panel").getByRole("button", { name: "Generate" }).click();
  await expect(page.getByTestId("dataset-panel").getByRole("button", { name: "Cancel" })).toBeVisible();
  await page.evaluate(() => (window as unknown as { __finishRun: () => void }).__finishRun());
  await expect(page.getByTestId("dataset-result")).toBeVisible();

  // The built-in staged procedure: intrinsics, rig, rig hand-eye.
  const calibrate = page.getByTestId("calibrate-panel");
  await calibrate.getByRole("combobox", { name: "Procedure", exact: true }).click();
  await page.getByRole("option", { name: "Hand-eye, rig" }).click();
  await expect(calibrate.getByTestId("procedure-choice")).toContainText("the rig's hand-eye");
  await calibrate.getByRole("button", { name: "Edit stages" }).click();
  const editor = calibrate.getByTestId("procedure-editor");
  await expect(editor.getByRole("region", { name: /^Stage \d$/ })).toHaveCount(3);

  // Free the rig in the hand-eye (G17.1's complete covariance) and hold k3 in the intrinsics.
  await editor
    .getByRole("radiogroup", { name: "Stage 3 Refine the rig in the hand-eye" })
    .getByRole("radio", { name: "Yes" })
    .click();
  await editor.getByRole("checkbox", { name: "Stage 1 Distortion default" }).click();
  await editor.getByRole("region", { name: "Stage 1" }).getByRole("switch", { name: "k3" }).click();

  // A stage moved before the one it seeds from does not check, and does not run.
  await editor.getByRole("button", { name: "Move Stage 3 up" }).click();
  await expect(editor.getByTestId("procedure-issues")).toContainText("is not an earlier stage");
  await expect(calibrate.getByRole("button", { name: "Calibrate" })).toBeDisabled();
  // It is Stage 2 now (stages are numbered by position).
  await editor.getByRole("button", { name: "Move Stage 2 down" }).click();
  await expect(editor.getByTestId("procedure-issues")).toHaveCount(0);

  await calibrate.getByRole("button", { name: "Calibrate" }).click();
  await expect(page.getByTestId("calibration-result")).toBeVisible();
  const calibrations = await page.evaluate(
    () =>
      (window as unknown as { __calibrations: { options: { procedure?: unknown }; keep: string }[] }).__calibrations,
  );
  expect(calibrations.at(-1)!.options.procedure).toEqual({
    id: "rig_handeye_edited",
    procedure: {
      stages: [
        { id: "intrinsics", problem: "planar_intrinsics", model: { sensor: "design", fix: { distortion: ["k3"] } } },
        { id: "rig", problem: "rig_extrinsics", seed: { intrinsics: { stage: "intrinsics" } } },
        expect.objectContaining({
          id: "handeye",
          problem: "rig_handeye",
          free: expect.objectContaining({ refine_rig: true }),
        }),
      ],
    },
  });
  expect(calibrations.at(-1)!.keep).toMatch(/-exact-rig_handeye_edited$/);
  // The examples are read-only; the desktop's bank keeps the edit, and it is then the choice.
  const keep = calibrate.getByRole("group", { name: "Keep the procedure" });
  await keep.getByRole("textbox", { name: "Procedure id" }).fill("rig_free");
  await keep.getByRole("textbox", { name: "Procedure name" }).fill("Rig hand-eye, rig refined");
  await keep.getByRole("button", { name: "Save to bank" }).click();
  await expect(calibrate.getByRole("combobox", { name: "Procedure", exact: true })).toContainText(
    "Rig hand-eye, rig refined",
  );
  await expect(calibrate.getByTestId("procedure-editor")).toHaveCount(0);
  const saved = await page.evaluate(
    () =>
      (JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>)[
        "/bank/library/procedures/rig_free.json"
      ],
  );
  const item = JSON.parse(saved!) as { id: string; procedure: { stages: { free?: object }[] } };
  expect(item.id).toBe("rig_free");
  expect(item.procedure.stages[2]!.free).toEqual({ refine_robot_poses: true, refine_rig: true });
});

test("a plain browser previews what a calibration observes", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await expect(page.getByRole("menuitem", { name: "Open scene…" })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: "Open files…" })).toBeVisible();
  await page.keyboard.press("Escape");

  // No dataset generation or calibration here: the observations of the open scene.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  // The controls panel's Dataset fold holds the preview (open: there is no dataset).
  const preview = page.getByTestId("simulate-panel").getByTestId("observation-preview");
  await expect(preview).toContainText("desktop app");
  await expect(page.getByTestId("dataset-panel")).toHaveCount(0);
  // closed_loop_ur5e: 24 captures of 2 cameras, and the 2592 points `etendue calibrate` reports.
  await expect(preview.getByTestId("observation-totals")).toHaveText("24 captures · 48 views · 2592 points");
  await page
    .getByRole("button", { name: /capture/i })
    .nth(2)
    .click();
  const view = page.getByTestId("observations").getByTestId("camera-view-cam_left");
  await expect(view).toHaveAttribute("data-observed", /^[1-9]\d*$/);
  // With noise: outliers are counted, and the totals follow the form.
  await preview.getByRole("radio", { name: "With noise" }).click();
  const outliers = preview.getByTestId("noise-form").getByRole("spinbutton", { name: "Outliers" });
  await outliers.fill("10");
  await outliers.press("Enter");
  await expect(preview.getByTestId("observation-totals")).toContainText(/2592 points \(\d+ outliers\)/);
});

test("a new project gets the starter library, takes a cell, and reopens", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });

  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "New project…" }).click();
  await expect(page.getByText("Opened proj")).toBeVisible();
  const disk = () =>
    page.evaluate(() => JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>);
  const files = await disk();
  expect(JSON.parse(files["/proj/etendue-project.json"]!)).toMatchObject({ name: "proj", cells: [] });
  expect(files["/proj/library/cameras/imx174_lm25hc.json"]).toBeDefined();
  // The example's scene stays open, to save into the project.
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible();

  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Save as a cell of proj…" }).click();
  await page.getByRole("textbox", { name: "Cell" }).fill("bench");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Saved as bench")).toBeVisible();
  const saved = await disk();
  expect((JSON.parse(saved["/proj/etendue-project.json"]!) as { cells: string[] }).cells).toEqual(["bench"]);
  expect(JSON.parse(saved["/proj/bench/scene.json"]!)).toHaveProperty("cameras");
  expect(saved["/proj/bench/scenario.json"]).toBeDefined();

  // A head designed in the Library Head Designer goes into the project's library.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Head Designer" }).click();
  await page.getByRole("button", { name: "Scheimpflug" }).click();
  await page.getByRole("button", { name: "Save to library" }).click();
  await expect(page.getByText("Saved Laser head")).toBeVisible();
  const head = JSON.parse((await disk())["/proj/library/heads/laser_head.json"]!) as {
    head: { camera: { optics: unknown } };
  };
  expect(head.head.camera.optics).toBeDefined();

  // And a stereo pair from the Rig Designer, its layout's cameras physical.
  await page.getByRole("radio", { name: "Rig Designer" }).click();
  await page.getByRole("button", { name: "Save to library" }).click();
  await expect(page.getByText("Saved Stereo pair")).toBeVisible();
  const rig = JSON.parse((await disk())["/proj/library/rigs/stereo_pair.json"]!) as {
    rig: { layout: { count: number; image_x: string; camera: { optics: unknown } } };
  };
  expect(rig.rig.layout).toMatchObject({ count: 2, image_x: "common" });
  expect(rig.rig.layout.camera.optics).toBeDefined();
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Scene", exact: true })
    .click();

  // The next session opens the project and its cell.
  await page.goto("/");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await expect(page.getByRole("menuitem", { name: "bench" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: "Stereo rig on the wrist, board on the table" })).toHaveCount(0);
  await page.keyboard.press("Escape");

  // Its datasets go into the project (ADR 0009), as do the calibration runs.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await expect(page.getByTestId("dataset-panel").getByRole("textbox", { name: "Output folder" })).toHaveValue(
    "/proj/datasets/bench",
  );
});

test("the Library workspace: a bank lens used in a project, edited, its copy updated, then deleted", async ({
  page,
}) => {
  await installShell(page);
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  const disk = () =>
    page.evaluate(() => JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>);
  const file = async (path: string) => {
    const text = (await disk())[path];
    return text === undefined ? undefined : (JSON.parse(text) as Record<string, unknown>);
  };
  const focal = async (path: string) =>
    ((await file(path))?.lens as { focal_length_m?: number } | undefined)?.focal_length_m;

  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  const list = page.getByTestId("library-list");
  const detail = page.getByTestId("library-detail");
  // The examples are the built-in layer, and read-only.
  await list.locator('[data-layer="builtin"][data-ref="lenses/lm25hc"]').click();
  await expect(detail.getByText("Built-in items are read-only")).toBeVisible();
  await expect(detail.getByRole("button", { name: "Use in project" })).toBeDisabled();

  // A lens made in the bank.
  await page.getByRole("button", { name: "New…" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByRole("textbox", { name: "Name" }).fill("Bench lens");
  await expect(dialog.getByRole("textbox", { name: /^Id/ })).toHaveValue("bench_lens");
  await dialog.getByRole("button", { name: "Create" }).click();
  await expect(page.getByText("Saved Bench lens")).toBeVisible();
  expect(await file("/bank/library/lenses/bench_lens.json")).toMatchObject({
    version: 3,
    id: "bench_lens",
    name: "Bench lens",
    lens: { focal_length_m: 0.025 },
  });

  // A new project uses it: a copy, with its origin.
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "New project…" }).click();
  await expect(page.getByText("Opened proj")).toBeVisible();
  const bankLens = list.locator('[data-layer="bank"][data-ref="lenses/bench_lens"]');
  const copy = list.locator('[data-layer="project"][data-ref="lenses/bench_lens"]');
  await bankLens.click();
  await detail.getByRole("button", { name: "Use in project" }).click();
  await expect(copy).toBeVisible();
  await expect(copy).toContainText("hides bank");
  await expect(bankLens).toContainText("hidden by project");
  expect(await file("/proj/library/lenses/bench_lens.json")).toMatchObject({
    id: "bench_lens",
    origin: { layer: "bank", reference: "lenses/bench_lens" },
  });
  await expect(detail.getByTestId("library-origin")).toContainText("lenses/bench_lens");

  // The bank's lens is measured again: the project's copy is stale.
  await bankLens.click();
  await detail.getByRole("spinbutton", { name: "Focal length" }).fill("35");
  await detail.getByRole("button", { name: "Save", exact: true }).click();
  await expect.poll(() => focal("/bank/library/lenses/bench_lens.json")).toBe(0.035);
  await expect(copy.getByText("stale")).toBeVisible();

  // Update copy brings it up to date, keeping its id.
  await copy.click();
  await expect(detail.getByText("Its source has changed")).toBeVisible();
  await detail.getByRole("button", { name: "Update copy" }).first().click();
  await expect(copy.getByText("stale")).toHaveCount(0);
  expect(await file("/proj/library/lenses/bench_lens.json")).toMatchObject({
    id: "bench_lens",
    lens: { focal_length_m: 0.035 },
    origin: { layer: "bank", reference: "lenses/bench_lens" },
  });

  // Deleting the copy removes its file; the bank's lens shows through again.
  await detail.getByRole("button", { name: "Delete…" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Delete" }).click();
  await expect(copy).toHaveCount(0);
  expect(await file("/proj/library/lenses/bench_lens.json")).toBeUndefined();
  await expect(bankLens).not.toContainText("hidden by project");
  expect(await file("/bank/library/lenses/bench_lens.json")).toBeDefined();
});

test("closing the window asks about unsaved changes, and closes on Discard", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  const close = () =>
    page.evaluate(() => (window as unknown as { __fire: (e: string) => void }).__fire("tauri://close-requested"));
  const destroyed = () => page.evaluate(() => (window as unknown as { __destroyed: boolean }).__destroyed);

  // Nothing unsaved: the window closes without a question.
  await close();
  await expect.poll(destroyed).toBe(true);
  await page.evaluate(() => ((window as unknown as { __destroyed: boolean }).__destroyed = false));

  await page.getByRole("treeitem", { name: /cam_left/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  const width = page.getByRole("spinbutton", { name: "width" });
  await width.fill("640");
  await width.press("Enter");
  await expect(page.getByTestId("dirty")).toBeVisible();
  await close();
  const ask = page.getByRole("dialog", { name: "Discard unsaved changes?" });
  await expect(ask).toContainText("Closing the window discards them");
  await ask.getByRole("button", { name: "Cancel" }).click();
  expect(await destroyed()).toBe(false);
  await close();
  await ask.getByRole("button", { name: "Discard" }).click();
  await expect.poll(destroyed).toBe(true);
});

test("a Library draft survives another workspace, and another item asks before discarding it", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  const list = page.getByTestId("library-list");
  const detail = page.getByTestId("library-detail");
  await page.getByRole("button", { name: "New…" }).click();
  await page.getByRole("dialog").getByRole("textbox", { name: "Name" }).fill("Bench lens");
  await page.getByRole("dialog").getByRole("button", { name: "Create" }).click();
  await expect(page.getByText("Saved Bench lens")).toBeVisible();
  const focal = detail.getByRole("spinbutton", { name: "Focal length" });
  await focal.fill("35");

  // Another workspace and back: the draft is still there.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Scene", exact: true })
    .click();
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await expect(focal).toHaveValue(/^35(\.0+)?$/);

  // Another item asks first; Cancel keeps the draft, Discard opens the other item.
  const other = list.locator('[data-layer="builtin"][data-ref="lenses/lm25hc"]');
  await other.click();
  const ask = page.getByRole("dialog", { name: "Discard unsaved changes?" });
  await expect(ask).toContainText("Bench lens");
  await ask.getByRole("button", { name: "Cancel" }).click();
  await expect(focal).toHaveValue(/^35(\.0+)?$/);
  await other.click();
  await ask.getByRole("button", { name: "Discard" }).click();
  await expect(detail.getByText("Built-in items are read-only")).toBeVisible();

  // The bank's lens is as it was saved.
  await list.locator('[data-layer="bank"][data-ref="lenses/bench_lens"]').click();
  await expect(focal).toHaveValue(/^25(\.0+)?$/);
});

test("a cell built from built-in items copies them into the project, and saves as a cell", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "New project…" }).click();
  await expect(page.getByText("Opened proj")).toBeVisible();
  const file = async (path: string) => {
    const text = await page.evaluate(
      (p) => (JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>)[p],
      path,
    );
    return text === undefined ? undefined : (JSON.parse(text) as unknown);
  };

  // The project's own default camera and target; a built-in mount.
  await page.getByRole("button", { name: "New cell…" }).click();
  await page
    .getByTestId("cell-steps")
    .getByRole("button", { name: /Mounting/ })
    .click();
  await page.getByRole("combobox", { name: "Mount (rig on the flange)", exact: true }).click();
  await page.getByRole("option", { name: /^Flange plate, 30 mm · built-in/ }).click();
  await page
    .getByTestId("cell-steps")
    .getByRole("button", { name: /Review/ })
    .click();
  await page.getByRole("button", { name: "Build cell" }).click();
  await expect(page.getByText("Built the cell")).toBeVisible({ timeout: 30_000 });
  await expect
    .poll(() => file("/proj/library/mounts/flange_plate_30mm.json"))
    .toMatchObject({ id: "flange_plate_30mm", origin: { layer: "builtin", reference: "mounts/flange_plate_30mm" } });

  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Save as a cell of proj…" }).click();
  await page.getByRole("textbox", { name: "Cell" }).fill("built");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Saved as built")).toBeVisible();
  expect(await file("/proj/built/scene.json")).toMatchObject({
    rigs: [{ id: "rig", parent: "ur5e/tool0", parent_se3_self: { translation: [0, 0, 0.03] } }],
    cameras: [{ id: "cam", parent: "rig" }],
  });
  expect(await file("/proj/built/scenario.json")).toMatchObject({ steps: [] });

  // The project's summary is written into its manifest, the cell's title with it.
  await page.getByRole("navigation", { name: "Workspaces" }).getByRole("button", { name: "Projects" }).click();
  const projects = page.getByTestId("projects-workspace");
  await projects.getByRole("button", { name: "Write a summary" }).click();
  await projects.getByRole("textbox", { name: "Goal" }).fill("Find a light for the ring grid.");
  await projects.getByRole("textbox", { name: "built" }).fill("Camera on a plate");
  await projects.getByRole("button", { name: "Save" }).click();
  await expect(projects.getByTestId("project-story")).toContainText("Find a light for the ring grid.");
  await expect(projects.getByRole("button", { name: "Camera on a plate" })).toBeVisible();
  expect(await file("/proj/etendue-project.json")).toMatchObject({
    goal: "Find a light for the ring grid.",
    titles: { built: "Camera on a plate" },
    cells: ["built"],
  });
});

test("the Projects workspace lists the data root's projects and opens a cell of one", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  const rail = page.getByRole("navigation", { name: "Workspaces" });
  await rail.getByRole("button", { name: "Projects", exact: true }).click();
  const projects = page.getByTestId("projects-workspace");
  // The open project once, and the others with what they are for.
  await expect(projects.getByText("etendue examples")).toHaveCount(1);
  await expect(projects.getByText("Which ring light suits a covered board.")).toBeVisible();
  await expect(projects.getByRole("button", { name: "Open project" })).toHaveCount(1);
});

test("a rendered ring grid is detected again with either kind of centre, and the two compared", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /^board/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  const panel = page.getByTestId("dataset-panel");
  await panel.getByRole("switch", { name: /Photometric ring centres/ }).click();
  await panel.getByRole("button", { name: "Generate" }).click();
  await expect(panel.getByRole("button", { name: "Cancel" })).toBeVisible();
  await page.evaluate(() => (window as unknown as { __finishRun: () => void }).__finishRun());
  await expect(panel.getByTestId("dataset-result")).toBeVisible();
  const requests = await page.evaluate(
    () => (window as unknown as { __requests: Record<string, unknown>[] }).__requests,
  );
  expect(requests[0]).toMatchObject({ ringgridPhotometric: true });

  // The render's detection, then the same images with the ellipses' centres: both are kept.
  const detection = page.getByTestId("detection-panel");
  await expect(detection.getByTestId("detection-error")).toContainText("0.05");
  await expect(detection.getByTestId("detection-compare")).toHaveCount(0);
  // The panel says which centres its figures are of; the other is one click.
  await expect(detection.getByRole("radio", { name: "photometric" })).toBeChecked();
  await detection.getByRole("radio", { name: "ellipse" }).click();
  await expect(detection.getByRole("radio", { name: "ellipse" })).toBeChecked();
  await expect(detection).toContainText("ellipse centres)");
  const compare = detection.getByTestId("detection-compare");
  await expect(compare).toContainText("0.1000 px");
  await expect(compare).toContainText("0.0500 px");
  const detects = await page.evaluate(() => (window as unknown as { __detects: Record<string, unknown>[] }).__detects);
  expect(detects).toEqual([{ output: "/repo/target/studio/ringgrid_cover_ur5e", ringgridPhotometric: false }]);
});
