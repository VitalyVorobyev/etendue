/**
 * "Render this pose" (the desktop app): the playhead's pose rendered with the project's
 * photometric document and the studio's overrides into `datasets/_preview/<cell>`, then shown
 * on the wall while the playhead stays there. The shell is mocked (`./shell`): the test checks
 * the request the studio sends and what it shows of the answer; the render itself is
 * `etendue_cli`'s (`src-tauri/src/photometric.rs` is tested in the shell).
 */

import { type Page, expect, test } from "@playwright/test";

import { installShell } from "./shell";

import { cellTab, workspace } from "./loaded";

const OUTPUT = "/proj/datasets/_preview/cover/0";
const DOCUMENT = {
  sensor: {
    pixel_pitch_m: 6.9e-6,
    resolution: [720, 540],
    well_depth_e: 33000,
    read_noise_e: 3.1,
    qe_curve: [[400, 0.5]],
  },
  wavelength_nm: 405,
  exposure: { type: "fixed", exposure_s: 0.02 },
  bits: 8,
  gain_dn_per_electron: 0.00776,
  blur: { cam: {} },
};

type W = Record<string, unknown>;

/** A project with the ring-grid cell saved as `cover`, a photometric document beside it (and `files`), reopened. */
async function openCell(page: Page, files: Record<string, string> = {}): Promise<void> {
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "New project…" }).click();
  await expect(page.getByText("Opened proj")).toBeVisible();
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Save as a cell of proj…" }).click();
  await page.getByRole("textbox", { name: "Cell" }).fill("cover");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Saved as cover")).toBeVisible();
  await page.evaluate(
    ([doc, more]) => {
      const disk = JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>;
      disk["/proj/photometric_cover.json"] = JSON.stringify(doc);
      sessionStorage.setItem("fake-disk", JSON.stringify({ ...disk, ...more }));
    },
    [DOCUMENT, files] as const,
  );
  await page.goto("/");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await cellTab(page, "Camera image");
}

test("renders the playhead's pose with the document and the overrides, and shows it there", async ({ page }) => {
  test.slow();
  await installShell(page);
  await openCell(page);
  // The controls panel: what the wall shows, and the fold that renders this pose.
  const panel = page.getByTestId("simulate-panel");
  // No dataset yet: nothing rendered to show.
  await expect(panel.getByRole("radio", { name: "Rendered" })).toBeDisabled();

  const strip = page.getByTestId("render-pose");
  await expect(strip.getByRole("combobox", { name: "Photometric document" })).toContainText("photometric_cover.json");
  await expect(strip.getByTestId("render-pose-doc")).toHaveText("blur of 1 cameras · 8 bit");
  // The document's values, until one is changed: then it is an override, and the live preview follows.
  const exposure = strip.getByTestId("setting-exposure");
  await expect(exposure.getByRole("spinbutton")).toHaveValue("20");
  await expect(exposure).toContainText("document");
  await exposure.getByRole("spinbutton").fill("10");
  await exposure.getByRole("spinbutton").press("Enter");
  await expect(exposure).toContainText("override");
  await expect(strip).toContainText("live preview ×0.500");
  // The light at another power.
  const power = strip.getByTestId("setting-ring_light power");
  await expect(power.getByRole("spinbutton")).toHaveValue("4");
  await power.getByRole("spinbutton").fill("2.5");
  await power.getByRole("spinbutton").press("Enter");
  await expect(power).toContainText("override");

  // At the second capture.
  await page.getByRole("button", { name: "Next marker" }).click();
  await page.getByRole("button", { name: "Next marker" }).click();
  await strip.getByTestId("render-pose-start").click();
  await expect(strip.getByRole("button", { name: "Cancel" })).toBeVisible();
  const request = await page.evaluate(() => ((window as unknown as W).__requests as Record<string, unknown>[]).at(-1));
  expect(request).toMatchObject({
    output: OUTPUT,
    render: true,
    samples: 32,
    sensor: null,
    photometric: { document: "/proj/photometric_cover.json", exposureS: 0.01 },
  });
  expect(request!.photometric).not.toHaveProperty("gainDnPerElectron");
  const steps = (request!.scenario as { steps: { type: string; robot?: string; q?: number[]; id?: string }[] }).steps;
  expect(steps.map((s) => s.type)).toEqual(["ptp_joints", "capture"]);
  expect(steps[0]).toMatchObject({ robot: "ur5e" });
  expect(steps[0]!.q).toHaveLength(6);
  expect(steps[1]).toMatchObject({ id: "preview" });
  expect((request!.scene as { lights: { power_w: number }[] }).lights[0]!.power_w).toBe(2.5);

  // The shell's answer: the render of `cam`, its detections.
  await page.evaluate((output) => {
    const w = window as unknown as W;
    w.__datasetIndexes = {
      [output]: {
        output,
        cameras: ["cam"],
        target: "board",
        points: 3,
        views: 1,
        visible: 3,
        inView: [],
        captures: [
          { id: "preview", sample: 0, t: 0, worldSe3Target: { rotation: [0, 0, 0, 1], translation: [0, 0, 0] } },
        ],
        images: [{ camera: "cam", target: ["preview"], laser: [] }],
        detector: "calibration-rs (test)",
        detection: [],
        stripeMethod: null,
        photometric: {
          wavelength_nm: 405,
          lens_transmission: 1,
          exposure: { type: "fixed", exposure_s: 0.01 },
          cameras: [{ camera: "cam", exposure: { exposure_s: 0.01 }, gain_dn_per_electron: 0.00776, bits: 8 }],
        },
        render: { samples: 32, lights: [{ id: "ring_light", power_w: 2.5 }] },
        calibration: [],
        problems: [],
      },
    };
    w.__captureMarks = {
      preview: {
        capture: "preview",
        views: [
          {
            camera: "cam",
            truth: [
              { point: 0, pixel: [100, 100] },
              { point: 1, pixel: [200, 100] },
              { point: 2, pixel: [300, 100] },
            ],
            blocked: 0,
            detected: [
              { point: 0, pixel: [100.2, 100] },
              { point: 1, pixel: [200.2, 100] },
            ],
            status: "ok",
            reason: null,
            check: { matched: 2, mislabelled: 0, unmatched: 0, rms_px: 0.2, max_px: 0.2 },
            stripeTruth: [],
            stripe: [],
            stripeCheck: null,
          },
        ],
      },
    };
    (w.__finishRun as () => void)();
  }, OUTPUT);

  await expect(strip.getByTestId("render-pose-status")).toHaveText("Attempt 1 is shown.");
  await expect(panel.getByRole("radio", { name: "Rendered" })).toBeChecked();
  const bar = page.getByTestId("rendered-bar");
  await expect(bar.getByTestId("rendered-dataset")).toContainText("this pose (0");
  const facts = panel.getByTestId("rendered-facts");
  await expect(facts.getByTestId("rendered-exposure")).toHaveText("exposure 10.0 ms · 0.00776 DN/e⁻ · 8 bit");
  await expect(facts.getByTestId("rendered-lights")).toHaveText("ring_light 2.50 W · 32 spp");
  await expect(page.getByTestId("rendered-frame-cam")).toHaveAttribute("data-capture", "preview");
  await expect(page.getByTestId("rendered-frame-cam")).toHaveAttribute(
    "src",
    new RegExp(`^${OUTPUT}/images/cam/preview\\.png\\?run=`),
  );
  await expect(page.getByTestId("detection-counts-cam")).toHaveText("found 2/3");
  await expect(page.getByTestId("detection-error-cam")).toHaveText("centre error 0.20 px");

  // The attempt, in the strip. A detector setting detects again in the same image, as another one.
  const attempts = page.getByTestId("attempts");
  await expect(attempts.getByTestId("attempt-1")).toContainText("1. found 2/3 · 0.20 px");
  const detector = panel.getByTestId("detector-panel");
  await detector.getByRole("radio", { name: "Photometric" }).click();
  await expect(attempts.getByTestId("attempt-2")).toContainText("detector ellipse centres → photometric centres");
  const detects = await page.evaluate(() => (window as unknown as W).__detects);
  expect(detects).toEqual([{ output: OUTPUT, detector: { ringgrid: { center_method: "photometric" } } }]);
  expect(await page.evaluate(() => ((window as unknown as W).__requests as unknown[]).length)).toBe(1);
  // Side by side, over the same image.
  await attempts.getByTestId("attempt-1").getByText("Compare").click();
  await expect(page.getByTestId("compare-1").locator("img")).toHaveAttribute("src", /preview\.png/);
  await expect(page.getByTestId("compare-2").getByTestId("detections-cam")).toHaveAttribute("data-found", "2");
  await attempts.getByTestId("attempt-1").getByText("Compare").click();
  await expect(page.getByTestId("compare")).toHaveCount(0);

  // A change of the exposure is asked of the kept renders by itself, without Blender.
  const requested = (n: number) =>
    page.waitForFunction((n) => ((window as unknown as W).__requests as unknown[]).length === n, n);
  const finish = (outcome: unknown) =>
    page.evaluate((outcome) => {
      const w = window as unknown as W;
      w.__runOutcome = outcome;
      (w.__finishRun as () => void)();
    }, outcome);
  await exposure.getByRole("spinbutton").fill("15");
  await exposure.getByRole("spinbutton").press("Enter");
  await requested(2);
  const instant = await page.evaluate(() => ((window as unknown as W).__requests as Record<string, unknown>[]).at(-1));
  expect(instant).toMatchObject({ reuse: { from: [OUTPUT], only: true }, photometric: { exposureS: 0.015 } });
  // They cannot show it: nothing fails, and it is not asked again.
  await finish({ kind: "needs_render" });
  await expect(strip.getByTestId("render-pose-start")).toBeEnabled();
  await expect(strip.getByTestId("render-pose-failure")).toHaveCount(0);
  await expect(attempts.getByTestId("attempt-3")).toHaveCount(0);
  // The next change they can: an attempt of its own.
  await power.getByRole("spinbutton").fill("3");
  await power.getByRole("spinbutton").press("Enter");
  await requested(3);
  await finish(undefined);
  await expect(attempts.getByTestId("attempt-3")).toContainText("ring_light 2.5 W → 3 W");
  await attempts.getByTestId("attempt-2").getByRole("button").first().click();

  // An edit of the cell keeps the image, and says it is of the cell before.
  await expect(page.getByTestId("attempt-stale")).toHaveCount(0);
  await page.getByRole("treeitem", { name: /ring_light/ }).click();
  await cellTab(page, "Element");
  await page.getByRole("button", { name: "Remove ring_light" }).click();
  await expect(page.getByTestId("attempt-stale")).toHaveText("before your last change");
  await expect(page.getByTestId("rendered-frame-cam")).toHaveAttribute("data-capture", "preview");
  await cellTab(page, "Camera image");

  // Elsewhere on the timeline it is not this pose's: the wall says so, and goes back on request.
  await page.getByRole("button", { name: "Next marker" }).click();
  await expect(page.getByTestId("no-frame-cam")).toContainText("the playhead is not at the rendered pose");
  await expect(strip.getByTestId("render-pose-status")).toContainText("The render is of another sample.");
  await strip.getByRole("button", { name: "Go to it" }).click();
  await expect(page.getByTestId("rendered-frame-cam")).toHaveAttribute("data-capture", "preview");
});

test("a light turned off is rendered at no power, and a failed render says why", async ({ page }) => {
  test.slow();
  await installShell(page);
  await openCell(page);
  const strip = page.getByTestId("render-pose");
  await strip.getByTestId("light-ring_light").getByRole("switch").click();
  await expect(strip.getByTestId("light-ring_light")).toContainText("override: off");
  await strip.getByRole("radio", { name: /^Final/ }).click();
  await strip.getByTestId("render-pose-start").click();
  const request = await page.evaluate(() => ((window as unknown as W).__requests as Record<string, unknown>[]).at(-1));
  expect((request!.scene as { lights: unknown[] }).lights).toMatchObject([{ id: "ring_light", power_w: 0 }]);
  expect(request).toMatchObject({ samples: 256 });
  await page.evaluate(() => {
    const w = window as unknown as W;
    w.__runOutcome = { kind: "failed", message: "Blender 4.2.0 found; etendue.toml pins 5.2" };
    (w.__finishRun as () => void)();
  });
  await expect(strip.getByTestId("render-pose-failure")).toHaveText("Blender 4.2.0 found; etendue.toml pins 5.2");
});

test("a cell's own photometric document wins, in Render this pose and in Generate", async ({ page }) => {
  test.slow();
  await installShell(page);
  // The cell's own document: green light, the same camera as the project's.
  await openCell(page, {
    "/proj/cover/photometric.json": JSON.stringify({ ...DOCUMENT, wavelength_nm: 525, bits: 10 }),
  });
  const strip = page.getByTestId("render-pose");
  const picker = strip.getByRole("combobox", { name: "Photometric document" });
  await expect(picker).toContainText("photometric.json (the cell's)");
  await expect(strip.getByTestId("render-pose-doc-why")).toHaveText("the cell's own");
  await expect(strip.getByTestId("render-pose-doc")).toHaveText("blur of 1 cameras · 10 bit");
  await strip.getByTestId("render-pose-start").click();
  const pose = await page.evaluate(() => ((window as unknown as W).__requests as Record<string, unknown>[]).at(-1));
  expect(pose).toMatchObject({ photometric: { document: "/proj/cover/photometric.json" } });
  await page.evaluate(() => {
    const w = window as unknown as W;
    w.__runOutcome = { kind: "cancelled" };
    (w.__finishRun as () => void)();
  });
  // The project's, chosen by name instead.
  await picker.click();
  await page.getByRole("option", { name: "photometric_cover.json" }).click();
  await expect(strip.getByTestId("render-pose-doc-why")).toHaveText("chosen here");

  await workspace(page, "Evaluate");
  // Generate renders with the cell's document too, and says so; a picture is a choice.
  const dataset = page.getByTestId("dataset-panel");
  const images = dataset.getByRole("combobox", { name: "Images" });
  await expect(images).toContainText("photometric.json (the cell's)");
  await expect(dataset.getByTestId("dataset-doc-why")).toHaveText("the cell's own");
  await expect(dataset.getByRole("textbox", { name: /Sensor model/ })).toHaveCount(0);
  await dataset.getByRole("button", { name: "Generate" }).click();
  await expect(dataset.getByRole("button", { name: "Cancel" })).toBeVisible();
  const generated = await page.evaluate(() =>
    ((window as unknown as W).__requests as Record<string, unknown>[]).at(-1),
  );
  expect(generated).toMatchObject({
    output: "/proj/datasets/cover",
    sensor: null,
    photometric: { document: "/proj/cover/photometric.json" },
  });
  await page.evaluate(() => ((window as unknown as W).__finishRun as () => void)());
  await images.click();
  await page.getByRole("option", { name: "Picture (no photometry)" }).click();
  await expect(dataset.getByTestId("dataset-doc-why")).toHaveCount(0);
  await expect(dataset.getByRole("textbox", { name: /Sensor model/ })).toBeVisible();
});

test("Generate asks before it replaces a dataset, and says what is there", async ({ page }) => {
  test.slow();
  await installShell(page);
  await openCell(page, { "/proj/datasets/cover/gt.json": "{}" });
  const written = Date.UTC(2026, 11, 18, 17, 55);
  await page.evaluate((writtenMs) => {
    (window as unknown as W).__datasetIndexes = {
      "/proj/datasets/cover": {
        output: "/proj/datasets/cover",
        writtenMs,
        cameras: ["cam"],
        target: "board",
        points: 3,
        views: 40,
        visible: 120,
        inView: [],
        captures: Array.from({ length: 20 }, (_, i) => ({
          id: `c${i}`,
          sample: i,
          t: i,
          worldSe3Target: { rotation: [0, 0, 0, 1], translation: [0, 0, 0] },
        })),
        images: [],
        detector: null,
        detection: [],
        stripeMethod: null,
        photometric: null,
        render: null,
        calibration: [],
        problems: [],
      },
    };
  }, written);
  await workspace(page, "Evaluate");
  const dataset = page.getByTestId("dataset-panel");
  const requests = () => page.evaluate(() => ((window as unknown as W).__requests as unknown[]).length);
  await dataset.getByRole("button", { name: "Generate" }).click();
  const ask = dataset.getByTestId("dataset-replace");
  await expect(ask).toContainText("Replace the dataset in cover?");
  await expect(ask.getByTestId("dataset-replace-what")).toContainText("It holds 40 views of 20 captures, written");
  await expect(dataset.getByRole("button", { name: "Generate" })).toBeDisabled();
  // Kept: nothing ran.
  await ask.getByRole("button", { name: "Keep it" }).click();
  await expect(ask).toHaveCount(0);
  expect(await requests()).toBe(0);
  // Replaced on request.
  await dataset.getByRole("button", { name: "Generate" }).click();
  await dataset.getByTestId("dataset-replace").getByRole("button", { name: "Replace" }).click();
  await expect(dataset.getByRole("button", { name: "Cancel" })).toBeVisible();
  expect(await requests()).toBe(1);
});

test("a cell without a project or a document renders without any set-up", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await cellTab(page, "Camera image");
  const strip = page.getByTestId("render-pose");
  await expect(strip.getByTestId("render-pose-typical")).toContainText("A typical camera");
  await strip.getByTestId("render-pose-start").click();
  const request = await page.evaluate(() => ((window as unknown as W).__requests as Record<string, unknown>[]).at(-1));
  expect(request).toMatchObject({
    cameras: ["cam"],
    scratch: true,
    photometric: {},
    detector: { ringgrid: { center_method: "ellipse" } },
  });
  expect(request!.output).toMatch(/^\/repo\/target\/studio\/_preview\/[\w-]+\/0$/);
});

test("in a browser, rendering a pose is the desktop app's", async ({ page }) => {
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await cellTab(page, "Camera image");
  await expect(page.getByTestId("render-pose-browser")).toContainText("desktop app");
  await expect(page.getByTestId("render-pose")).toHaveCount(0);
});
