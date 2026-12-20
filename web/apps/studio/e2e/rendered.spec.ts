/**
 * The camera wall's Rendered source (the desktop app): a rendered dataset's Blender frames at the
 * capture nearest the playhead, with the detector's output against the truth. The shell is mocked
 * (`./shell`); the dataset is the ground truth `etendue gt` writes for closed_loop_ur5e in the
 * global setup, with a detection made from it (each point 0.3 px off, the first one missed). The
 * Rust side is tested in `src-tauri` (`datasets_tests.rs`); this checks the wiring.
 */

import { readFileSync } from "node:fs";

import { type Page, expect, test } from "@playwright/test";

import { ROOT } from "./global-setup";
import { installShell } from "./shell";

const OUTPUT = "/repo/target/studio/closed_loop_ur5e";

interface GtPoint {
  point: number;
  pixel?: [number, number];
  occluded?: string;
}
interface GtCapture {
  id: string;
  sample: number;
  t: number;
  world_se3_target: unknown;
  views: { camera: string; points: GtPoint[] }[];
}

/** The index and the first captures' marks the mocked shell answers with. */
function dataset() {
  const gt = JSON.parse(readFileSync(`${ROOT}target/e2e/calibrate/gt.json`, "utf8")) as {
    cameras: { id: string }[];
    target: { id: string; points: unknown[] };
    captures: GtCapture[];
  };
  const ids = gt.captures.map((c) => c.id);
  const index = {
    output: OUTPUT,
    cameras: gt.cameras.map((c) => c.id),
    target: gt.target.id,
    points: gt.target.points.length,
    views: gt.captures.length * gt.cameras.length,
    visible: 0,
    inView: [],
    captures: gt.captures.map((c) => ({ id: c.id, sample: c.sample, t: c.t, worldSe3Target: c.world_se3_target })),
    // cam_right was not rendered.
    images: [
      { camera: "cam_left", target: ids, laser: [] },
      { camera: "cam_right", target: [], laser: [] },
    ],
    detector: "calibration-rs 1.4.0 (test)",
    detection: [],
    stripeMethod: null,
    photometric: {
      wavelength_nm: 405,
      lens_transmission: 0.85,
      exposure: { type: "fixed", exposure_s: 0.02 },
      cameras: [{ camera: "cam_left", exposure: { exposure_s: 0.02 }, gain_dn_per_electron: 0.0775, bits: 8 }],
    },
    render: { samples: 256, lights: [{ id: "ring", power_w: 2.5 }] },
    calibration: [{ camera: "cam_left", rmsPx: 0.123, points: 100 }],
    problems: [],
  };
  const marks: Record<string, unknown> = {};
  for (const c of gt.captures.slice(0, 3)) {
    marks[c.id] = {
      capture: c.id,
      views: c.views.map((v) => {
        const truth = v.points.filter((p) => p.pixel && !p.occluded).map((p) => ({ point: p.point, pixel: p.pixel! }));
        const detected = truth.slice(1).map((p) => ({ point: p.point, pixel: [p.pixel[0] + 0.3, p.pixel[1]] }));
        return {
          camera: v.camera,
          truth,
          blocked: 0,
          detected,
          status: "ok",
          reason: null,
          check: { matched: detected.length, mislabelled: 0, unmatched: 0, rms_px: 0.3, max_px: 0.3 },
          stripeTruth: [],
          stripe: [],
          stripeCheck: null,
        };
      }),
    };
  }
  return { index, marks, ids, truth: (marks[ids[0]!] as { views: { truth: unknown[] }[] }).views[0]!.truth.length };
}

async function generate(page: Page): Promise<void> {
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
}

test("the wall shows a rendered dataset's frames and detections at the nearest capture", async ({ page }) => {
  test.slow();
  await installShell(page);
  const { index, marks, ids, truth } = dataset();
  await page.addInitScript(
    ([i, m]) => {
      const w = window as unknown as Record<string, unknown>;
      w.__datasetIndex = i;
      w.__captureMarks = m;
    },
    [index, marks] as const,
  );
  await generate(page);

  // What the wall shows is set in the controls panel, which also says what the frames were made with.
  const panel = page.getByTestId("simulate-panel");
  await expect(panel.getByRole("radio", { name: "Rendered" })).toBeChecked();
  const facts = panel.getByTestId("rendered-facts");
  await expect(facts).toContainText("synthetic render");
  await expect(facts.getByTestId("rendered-exposure")).toHaveText("exposure 20.0 ms · 0.0775 DN/e⁻ · 8 bit");
  await expect(facts.getByTestId("rendered-lights")).toHaveText("ring 2.50 W · 256 spp");
  // The wall's one line: the capture, the dataset, the source.
  const bar = page.getByTestId("observations").getByTestId("rendered-bar");
  await expect(bar.getByTestId("rendered-dataset")).toHaveText("closed_loop_ur5e");
  await expect(page.getByTestId("camera-wall-source")).toHaveText("Blender render (synthetic)");

  // The playhead starts before the first capture: its frame, labelled with the distance.
  await expect(bar.getByTestId("rendered-capture")).toHaveText(ids[0]!);
  await expect(bar.getByTestId("rendered-offset")).toContainText("nearest capture");
  const frame = page.getByTestId("rendered-frame-cam_left");
  await expect(frame).toHaveAttribute("data-capture", ids[0]!);
  await expect(frame).toHaveAttribute("src", new RegExp(`^${OUTPUT}/images/cam_left/${ids[0]}\\.png\\?run=`));
  // A camera without an image says so.
  await expect(page.getByTestId("no-frame-cam_right")).toContainText(`No image of cam_right at ${ids[0]}`);

  // The detections against the truth: one missed, 0.3 px off; the calibration's RMS.
  await expect(page.getByTestId("detection-counts-cam_left")).toHaveText(`found ${truth - 1}/${truth}`);
  await expect(page.getByTestId("detection-error-cam_left")).toHaveText("centre error 0.30 px");
  await expect(page.getByTestId("detections-cam_left")).toHaveAttribute("data-found", String(truth - 1));
  await expect(page.getByTestId("calibration-rms-cam_left")).toHaveText("reprojection 0.12 px");
  await expect(page.getByTestId("calibration-rms-cam_right")).toHaveCount(0);

  // Stepping goes capture to capture (the first step to the first, ahead of the playhead).
  const next = bar.getByRole("button", { name: "Next capture" });
  await next.click();
  await expect(bar.getByTestId("rendered-capture")).toHaveText(ids[0]!);
  await expect(bar.getByTestId("rendered-offset")).toHaveCount(0);
  await next.click();
  await expect(frame).toHaveAttribute("data-capture", ids[1]!);
  await next.click();
  await expect(frame).toHaveAttribute("data-capture", ids[2]!);
  await bar.getByRole("button", { name: "Previous capture" }).click();
  await expect(frame).toHaveAttribute("data-capture", ids[1]!);
  await expect(page.getByTestId("detection-counts-cam_left")).toHaveText(`found ${truth - 1}/${truth}`, {
    timeout: 10_000,
  });

  // Detections off, then the live preview: no frame, no bar.
  await panel.getByText("Detections", { exact: true }).click();
  await expect(page.getByTestId("detections-cam_left")).toHaveCount(0);
  await panel.getByRole("radio", { name: "Live preview" }).click();
  await expect(frame).toHaveCount(0);
  await expect(bar).toHaveCount(0);
  await expect(facts).toHaveCount(0);
  await expect(page.getByTestId("camera-wall-source")).toHaveText("Live preview · real-time approximation");
});

test("a dataset of another program has no frame for the pose", async ({ page }) => {
  test.slow();
  await installShell(page);
  const { index, marks, ids } = dataset();
  // The dataset's target 1 mm off where this bake puts it.
  const moved = {
    ...index,
    captures: index.captures.map((c) => {
      const pose = c.worldSe3Target as { rotation: number[]; translation: number[] };
      return {
        ...c,
        worldSe3Target: { ...pose, translation: [pose.translation[0]! + 1e-3, ...pose.translation.slice(1)] },
      };
    }),
  };
  await page.addInitScript(
    ([i, m]) => {
      const w = window as unknown as Record<string, unknown>;
      w.__datasetIndex = i;
      w.__captureMarks = m;
    },
    [moved, marks] as const,
  );
  await generate(page);
  await expect(page.getByTestId("no-frame-cam_left")).toContainText(`The dataset's ${ids[0]} is of another pose`);
  await expect(page.getByTestId("rendered-frame-cam_left")).toHaveCount(0);
});

test("in a browser the wall has no Rendered source, and says why", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  const images = page.getByTestId("camera-wall-images");
  await expect(images).toHaveAttribute("title", /desktop app/);
  await expect(images.getByRole("radio", { name: "Rendered" })).toBeDisabled();
  await expect(images.getByRole("radio", { name: "Live preview" })).toBeChecked();
  await expect(page.getByTestId("rendered-bar")).toHaveCount(0);
});
