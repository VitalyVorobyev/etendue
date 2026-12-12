/**
 * The Real workspace's replay (P24e) against the mocked shell (`./shell`): the cell panel edits
 * and checks the cell, a replay shows its stage, image count and elapsed time and can be
 * cancelled, a kept replay is shown again (its images with their detections and residuals, its
 * report beside the real run's), a failed calibration is a result, and a browser edits and saves
 * the cell but cannot replay.
 *
 * The report fixture is synthetic (`fixtures/replay_report_demo_rig.json`, checked against the
 * Rust type's schema in `src/real/replay/replay.test.ts`); the images are generated grey PNGs.
 * With `ETENDUE_SHOTS=<folder>` the tests save screenshots of the panel there.
 */

import { readFileSync } from "node:fs";
import { deflateSync } from "node:zlib";

import { type Page, expect, test } from "@playwright/test";

import type { ReplayImage, ReplayReport } from "../src/kernel/replay";
import { installShell } from "./shell";

const REPORT = JSON.parse(
  readFileSync(new URL("./fixtures/replay_report_demo_rig.json", import.meta.url), "utf8"),
) as ReplayReport;
const CELL = JSON.parse(
  readFileSync(new URL("../../../../examples/cell_table.json", import.meta.url), "utf8"),
) as unknown;
const DATASETS = "/repo/target/studio/real";
const v = (x: number | null | undefined) => (x == null ? "null" : String(x));

/** A grey PNG of `w` × `h` with a darker square grid, as a stand-in render. */
function png(w: number, h: number): Buffer {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (b: Buffer) => {
    let c = 0xffffffff;
    for (const x of b) c = crcTable[(c ^ x) & 0xff]! ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, data: Buffer) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const sum = Buffer.alloc(4);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([len, body, sum]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(w, 0);
  header.writeUInt32BE(h, 4);
  header.set([8, 0, 0, 0, 0], 8);
  const rows = Buffer.alloc((w + 1) * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) rows[y * (w + 1) + 1 + x] = (Math.floor(x / 30) + Math.floor(y / 30)) % 2 ? 200 : 60;
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** Two cameras, three views each: a 4 × 3 grid of true points, the detections near them. */
function images(calibrated: boolean): ReplayImage[] {
  return ["cam0", "cam1"].flatMap((camera) =>
    [0, 1, 2].map((k) => {
      const truth: [number, number][] = [];
      for (let j = 0; j < 3; j++) for (let i = 0; i < 4; i++) truth.push([70 + 60 * i + k, 60 + 60 * j]);
      // The last view misses one point.
      const seen = k === 2 ? truth.slice(1) : truth;
      return {
        camera,
        capture: String(k).padStart(4, "0"),
        image: `dataset/images/${camera}/${String(k).padStart(4, "0")}.png`,
        size: [320, 240] as [number, number],
        truth,
        detected: seen.map(([x, y], i) => ({
          pixel: [x + 0.02 * ((i % 3) - 1), y + 0.015 * ((i % 2) * 2 - 1)] as [number, number],
          ...(calibrated ? { projected: [x, y] as [number, number] } : {}),
        })),
      };
    }),
  );
}

const FAILED: ReplayReport = (() => {
  const { calibration: _, ...rest } = REPORT;
  return {
    ...rest,
    calibration_error:
      "calibrating dataset/dataset.toml: the 3 views do not determine the camera intrinsics: tilt the board about both of its axes from view to view",
  };
})();

/** The mocked shell with two kept real runs: `demo_rig` (a rig, one replay kept) and `demo_cam` (one camera). */
async function openReal(page: Page): Promise<void> {
  await installShell(page);
  await page.route("**/replays/**/*.png", (route) =>
    route.fulfill({ status: 200, contentType: "image/png", body: png(320, 240) }),
  );
  await page.addInitScript(
    ([report, imgs, datasets]) => {
      const w = window as unknown as Record<string, unknown>;
      const kept = (name: string, replays: string[]) => ({
        name,
        folder: `${datasets}/${name}`,
        real: true,
        twin: false,
        split_half: false,
        replays,
      });
      const run = (topology: string) =>
        JSON.stringify({ reports: [{ real: { topology, usable_views: 3, total_views: 3 } }] });
      w.__keptReal = [kept("demo_cam", []), kept("demo_rig", ["table"])];
      w.__files = {
        [`${datasets}/demo_rig/real/config.json`]: JSON.stringify({ version: 2 }),
        [`${datasets}/demo_rig/real/report.json`]: run("rig_handeye"),
        [`${datasets}/demo_rig/replays/table/replay_report.json`]: JSON.stringify(report),
        [`${datasets}/demo_cam/real/config.json`]: JSON.stringify({ version: 2 }),
        [`${datasets}/demo_cam/real/report.json`]: run("single_cam_handeye"),
      };
      w.__replayImages = imgs;
      w.__replayReport = report;
    },
    [REPORT, images(true), DATASETS] as const,
  );
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("radio", { name: "Real" }).click();
  await expect(page.getByTestId("real-panel")).toBeVisible();
}

/** Show the kept real run `name`, then the Replay view. */
async function replayView(page: Page, name: string): Promise<void> {
  await page.getByTestId("real-kept").getByRole("button", { name }).click();
  await page.getByRole("radio", { name: "Replay" }).click();
  await expect(page.getByTestId("replay-run")).toContainText(name);
}

async function shot(page: Page, name: string): Promise<void> {
  const dir = process.env.ETENDUE_SHOTS;
  if (dir) await page.screenshot({ path: `${dir}/${name}.png` });
}

test("a browser edits and saves a replay's cell, and cannot replay", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("radio", { name: "Real" }).click();
  const panel = page.getByTestId("replay-panel");
  await expect(panel.getByText("Replays run in the desktop app", { exact: true })).toBeVisible();
  await expect(panel.getByRole("button", { name: "Replay", exact: true })).toBeDisabled();
  await expect(panel.getByTestId("replay-blocked")).toHaveText("Replays run in the desktop app.");
  // An inner radius past the outer one is refused where it is typed.
  const inner = panel.getByRole("spinbutton", { name: "The table's inner radius" });
  await inner.fill("400");
  await inner.press("Enter");
  await expect(panel.getByRole("alert")).toHaveText("The outer radius must be larger than the inner.");
  await inner.fill("100");
  await inner.press("Enter");
  await expect(panel.getByRole("alert")).toHaveCount(0);
  // The surface, the E-Ink panel of the library, shown from its file.
  const preset = panel.getByRole("combobox", { name: "Surface preset" });
  await expect(preset).toContainText("E-Ink ED103TC2");
  // One line, cut short; the whole name in its tooltip.
  const box = (await preset.boundingBox())!;
  expect(box.height).toBeLessThan(40);
  await expect(panel.locator("div[title^='E-Ink ED103TC2']")).toHaveCount(1);
  await shot(page, "replay-browser-cell");
  // Saved, the cell is the example's with the one edit, in metres.
  const download = page.waitForEvent("download");
  await panel.getByRole("button", { name: "Save cell…" }).click();
  const file = await download;
  expect(file.suggestedFilename()).toBe("cell.json");
  const saved = JSON.parse(readFileSync(await file.path(), "utf8")) as { table: Record<string, unknown> };
  expect(saved).toEqual({ ...(CELL as object), table: { ...(CELL as { table: object }).table, inner_radius_m: 0.1 } });
});

test("a kept replay shows again: its images with detections, its report beside the real run", async ({ page }) => {
  await openReal(page);
  await replayView(page, "demo_rig");
  await page.getByTestId("replay-kept").getByRole("button", { name: "table" }).click();
  const report = page.getByTestId("replay-report");
  await expect(report).toContainText("demo_rig");
  const folders = await page.evaluate(() => (window as unknown as { __replayFolders: string[] }).__replayFolders);
  expect(folders).toEqual([`${DATASETS}/demo_rig/replays/table`]);

  // What each camera's images show, as the report has it.
  for (const c of REPORT.cameras) {
    const row = report.getByTestId("replay-levels").locator(`tr[data-camera="${c.camera}"]`);
    const shown = await row.locator("[data-value]").evaluateAll((els) => els.map((e) => e.getAttribute("data-value")));
    expect(shown).toEqual(
      [
        c.exposure.exposure_s,
        c.white_dn,
        c.black_dn,
        c.michelson,
        c.saturated_fraction,
        c.features_detected,
        c.features_expected,
        c.detection_rms_px,
      ].map(v),
    );
  }
  // The calibration against its truth, beside the real run: RMS, and the hand-eye both ways.
  const cal = REPORT.calibration!;
  const versus = await report
    .getByTestId("replay-versus")
    .locator("[data-value]")
    .evaluateAll((els) => els.map((e) => e.getAttribute("data-value")));
  expect(versus.slice(0, 11)).toEqual(
    [
      cal.residuals.rms_px,
      REPORT.real.rms_px,
      cal.residuals.mean_px,
      REPORT.real.mean_px,
      cal.residuals.count,
      REPORT.real.count,
      cal.handeye[0],
      cal.handeye[1],
      cal.handeye_position_mm,
      cal.handeye_lever_m,
      cal.target![0],
    ].map(v),
  );
  await expect(report.getByTestId("replay-cameras").locator('tr[data-camera="cam1"]')).toContainText("+0.031");

  // The images: view by view, camera by camera, the marks drawn over them.
  const view = page.getByTestId("replay-view");
  await expect(view).toHaveText("view 1 of 3 · 0000");
  await expect(page.getByTestId("replay-image")).toHaveAttribute(
    "src",
    `${DATASETS}/demo_rig/replays/table/dataset/images/cam0/0000.png`,
  );
  await expect(page.getByTestId("replay-view-stats")).toContainText("12 of 12 points detected");
  // A replay's image opens fit to the pane, however small it is.
  await expect(page.getByRole("application", { name: "cam0 replay image" })).toHaveAttribute("data-fit", /.*/);
  const marks = page.getByTestId("replay-marks");
  expect(Number(await marks.getAttribute("data-marks"))).toBeGreaterThan(12);
  await shot(page, "replay-kept");
  await page.getByRole("button", { name: "Next view" }).click();
  await page.getByRole("button", { name: "Next view" }).click();
  await expect(view).toHaveText("view 3 of 3 · 0002");
  await expect(page.getByTestId("replay-view-stats")).toContainText("11 of 12 points detected");
  await page.getByRole("combobox", { name: "Replay camera" }).click();
  await page.getByRole("option", { name: "cam1" }).click();
  await expect(page.getByTestId("replay-image")).toHaveAttribute("src", /cam1\/0002\.png$/);
  await expect(page.getByRole("application", { name: "cam1 replay image" })).toHaveAttribute("data-fit", /.*/);
  // The true points alone.
  await page.getByRole("button", { name: "Detections and residuals" }).click();
  await expect(marks).toHaveAttribute("data-marks", "12");
});

test("a replay shows its progress, can be cancelled, and a failed calibration is a result", async ({ page }) => {
  await openReal(page);
  await replayView(page, "demo_rig");
  const panel = page.getByTestId("replay-panel");
  const name = panel.getByRole("textbox", { name: "Replay name" });
  await name.fill("bad name");
  await expect(panel.getByRole("alert")).toContainText("letters, digits, -, _ or .");
  await expect(panel.getByRole("button", { name: "Replay", exact: true })).toBeDisabled();
  await name.fill("table-2");
  await panel.getByRole("button", { name: "Replay", exact: true }).click();
  const progress = panel.getByTestId("replay-progress");
  await expect(progress.getByRole("progressbar", { name: "Replay" })).toBeVisible();
  await expect(progress).toContainText("Rendering: image 3 of 16");
  await expect(progress).toContainText("Replaying table-2");
  await expect(page.getByTestId("replay-elapsed")).toHaveText(/^0:0\d$/);
  // While it runs the cell is not edited.
  await expect(panel.getByRole("spinbutton", { name: "The table's inner radius" })).toBeDisabled();
  await shot(page, "replay-running");
  await progress.getByRole("button", { name: "Cancel" }).click();
  await expect(panel.getByRole("button", { name: "Replay", exact: true })).toBeEnabled();
  await expect(panel.getByText("The replay failed")).toHaveCount(0);
  await expect(page.getByTestId("replay-report")).toHaveCount(0);

  // Again, its calibration failing: the report says why, and the images are still there.
  await page.evaluate(
    ([failed, imgs]) => {
      const w = window as unknown as Record<string, unknown>;
      w.__replayReport = failed;
      w.__replayImages = imgs;
    },
    [FAILED, images(false)] as const,
  );
  await panel.getByRole("button", { name: "Replay", exact: true }).click();
  await page.evaluate(() => (window as unknown as { __finishReplay: () => void }).__finishReplay());
  const report = page.getByTestId("replay-report");
  await expect(report.getByText("calibration failed", { exact: true })).toBeVisible();
  await expect(report.getByTestId("replay-calibration-error")).toHaveText(FAILED.calibration_error!);
  await expect(report.getByTestId("replay-versus")).toHaveCount(0);
  await expect(page.getByTestId("replay-view")).toHaveText("view 1 of 3 · 0000");
  await expect(page.getByTestId("replay-view-stats")).toHaveText("12 of 12 points detected");
  await shot(page, "replay-failed");
  const asked = await page.evaluate(() => (window as unknown as { __replays: unknown[] }).__replays);
  expect(asked).toEqual([
    { run: `${DATASETS}/demo_rig/real`, name: "table-2", cell: CELL, origin: null, cpu: false, coverModel: null },
    { run: `${DATASETS}/demo_rig/real`, name: "table-2", cell: CELL, origin: null, cpu: false, coverModel: null },
  ]);
});

test("the cover models a single-camera hand-eye refuses are refused before a replay", async ({ page }) => {
  await openReal(page);
  await replayView(page, "demo_cam");
  const panel = page.getByTestId("replay-panel");
  await expect(panel.getByRole("button", { name: "Replay", exact: true })).toBeEnabled();
  // A cover on the surface: the CLI's default model, stated, is refused for one camera.
  await panel.getByRole("switch", { name: /^Cover/ }).click();
  await expect(panel.getByRole("alert")).toContainText("single-camera hand-eye workflow models no cover");
  await expect(panel.getByRole("button", { name: "Replay", exact: true })).toBeDisabled();
  await panel.getByRole("combobox", { name: "Cover model" }).click();
  await expect(page.getByRole("option", { name: /^estimate/ })).toBeDisabled();
  await page.getByRole("option", { name: /^none/ }).click();
  await expect(panel.getByRole("alert")).toHaveCount(0);
  await expect(panel.getByRole("button", { name: "Replay", exact: true })).toBeEnabled();
  await panel.getByRole("button", { name: "Replay", exact: true }).click();
  await page.evaluate(() => (window as unknown as { __finishReplay: () => void }).__finishReplay());
  const asked = await page.evaluate(
    () =>
      (window as unknown as { __replays: { coverModel: string; cell: { surface: { cover?: unknown } } }[] }).__replays,
  );
  expect(asked[0]!.coverModel).toBe("none");
  expect(asked[0]!.cell.surface.cover).toBeDefined();
});
