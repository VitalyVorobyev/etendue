/**
 * The Real workspace (P20e, gate G20e) against the mocked shell (`./shell`): what it sends, how it
 * shows progress and a cancel, and that the numbers it shows are the CLI's report bit for bit.
 *
 * The fixtures are `etendue real twin --trials 20 --seed 0`'s `twin_report.json` on the public
 * `kuka_1` and `DS8`, and `kuka_1`'s split-half check as the shell's `real_split_half` returns it,
 * written by the shell's G20e test, which checks the studio's commands against the CLI byte for
 * byte (`src-tauri/src/real_tests.rs`, `ETENDUE_WRITE_FIXTURES=1`). Every number a table shows
 * carries the report's value as `data-value`, so the checks below read back exactly what the CLI
 * wrote.
 */

import { readFileSync } from "node:fs";

import { type Locator, type Page, expect, test } from "@playwright/test";

import type { SplitHalfView, TwinReport } from "../src/kernel/real";
import { residual } from "../src/units";
import { installShell } from "./shell";

const fixture = <T>(name: string): T =>
  JSON.parse(readFileSync(new URL(`./fixtures/${name}`, import.meta.url), "utf8")) as T;
const KUKA = fixture<TwinReport>("real_twin_kuka_1.json");
const DS8 = fixture<TwinReport>("real_twin_DS8.json");
const SPLIT = fixture<SplitHalfView>("real_split_half_kuka_1.json");

/** A value as the page writes it into `data-value` (JS's shortest round trip of the double). */
const v = (x: number | null | undefined) => (x == null ? "null" : String(x));

/** The `data-value`s inside `l`, in document order. */
function values(l: Locator): Promise<string[]> {
  return l.locator("[data-value]").evaluateAll((els) => els.map((e) => e.getAttribute("data-value") ?? ""));
}

async function openReal(page: Page): Promise<void> {
  await installShell(page);
  await page.addInitScript(
    ([kuka, ds8, split]) => {
      const w = window as unknown as Record<string, unknown>;
      w.__twinReports = { kuka_1: kuka, DS8: ds8 };
      w.__splitHalf = split;
    },
    [KUKA, DS8, SPLIT] as const,
  );
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByRole("radio", { name: "Real Dataset & Replay" }).click();
  await expect(page.getByTestId("real-panel")).toBeVisible();
}

async function choose(page: Page, label: string, option: string): Promise<void> {
  await page.getByRole("combobox", { name: label, exact: true }).click();
  await page.getByRole("option", { name: new RegExp(`^${option}`) }).click();
}

/** Twin `id` and let the mocked twin finish. */
async function twin(page: Page, id: string): Promise<Locator> {
  const panel = page.getByTestId("real-panel");
  await choose(page, "Dataset", id);
  await panel.getByRole("button", { name: "Twin" }).click();
  await expect(panel.getByText("Twin trials: 4 of 20")).toBeVisible();
  await page.evaluate(() => (window as unknown as { __finishTwin: () => void }).__finishTwin());
  const report = page.getByTestId("twin-report");
  await expect(report).toContainText(id);
  return report;
}

test("a browser's Real workspace edits a replay's cell only", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByRole("radio", { name: "Real Dataset & Replay" }).click();
  await expect(page.getByTestId("replay-panel")).toBeVisible();
  // No real datasets, twins or the switch to them.
  await expect(page.getByTestId("real-panel")).toHaveCount(0);
  await expect(page.getByRole("radio", { name: "Twin" })).toHaveCount(0);
});

test("a twin shows progress, can be cancelled, and runs again", async ({ page }) => {
  await openReal(page);
  const panel = page.getByTestId("real-panel");
  // A dataset local/datasets.toml does not have cannot be chosen.
  await page.getByRole("combobox", { name: "Dataset", exact: true }).click();
  await expect(page.getByRole("option", { name: /^private_rig/ })).toBeDisabled();
  await page.getByRole("option", { name: /^kuka_1/ }).click();
  await panel.getByRole("button", { name: "Twin" }).click();
  await expect(panel.getByRole("progressbar", { name: "Real run" })).toBeVisible();
  await expect(panel.getByText("Twin trials: 4 of 20")).toBeVisible();
  // The run outlives the workspace: away and back, it still shows.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Scene", exact: true })
    .click();
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await panel.getByRole("button", { name: "Cancel" }).click();
  await expect(panel.getByRole("button", { name: "Twin" })).toBeEnabled();
  await expect(page.getByTestId("twin-report")).toHaveCount(0);
  await expect(panel.getByRole("alert")).toHaveCount(0);
  // An export instead of a calibration, picked in a dialog.
  await panel.getByRole("radio", { name: "calibration-rs export" }).click();
  await expect(panel.getByRole("button", { name: "Twin" })).toBeDisabled();
  await panel.getByRole("button", { name: "Choose export…" }).click();
  await expect(panel.getByTestId("real-export")).toHaveText("calibration.json");
  await panel.getByRole("button", { name: "Twin" }).click();
  await page.evaluate(() => (window as unknown as { __finishTwin: () => void }).__finishTwin());
  await expect(page.getByTestId("twin-report")).toContainText("kuka_1");
  const asked = await page.evaluate(() => (window as unknown as { __real: unknown[] }).__real);
  expect(asked).toEqual([
    { cmd: "real_calibrate", dataset: "kuka_1", export: null },
    { cmd: "real_twin", run: "/repo/target/studio/real/kuka_1/real", trials: 20, seed: 0 },
    { cmd: "real_calibrate", dataset: "kuka_1", export: "/data/kuka_1/vcal/calibration.json" },
    { cmd: "real_twin", run: "/repo/target/studio/real/kuka_1/real", trials: 20, seed: 0 },
  ]);
});

for (const [id, fx] of [
  ["kuka_1", KUKA],
  ["DS8", DS8],
] as const) {
  test(`${id}: the studio shows the CLI's twin report bit for bit`, async ({ page }) => {
    await openReal(page);
    const report = await twin(page, id);
    await expect(report).toContainText(`${fx.usable_views} of ${fx.total_views} views`);
    if (fx.rejected.length > 0) {
      await report.getByText("Detections the dataset runner left out").click();
      await expect(report.getByTestId("real-rejected").getByRole("listitem")).toHaveCount(fx.rejected.length);
    }

    // The noise the twin was observed with.
    const n = fx.noise;
    expect(await values(report.getByTestId("real-noise"))).toEqual(
      [
        n.pixel_sigma_px,
        ...((n.laser_sigma_px ?? 0) > 0 ? [n.laser_sigma_px] : []),
        n.robot_rot_sigma_rad,
        n.robot_trans_sigma_m,
        ...(fx.view_scatter != null ? [fx.view_scatter] : []),
      ].map(v),
    );
    // Each camera: RMS real / twin, ratio, the scores, the radial rings; as the CLI wrote them.
    const cameras = report.getByTestId("real-cameras");
    for (const c of fx.versus.cameras) {
      const row = cameras.locator(`tr[data-camera="${c.camera}"]`);
      expect(await values(row)).toEqual(
        [
          c.real.rms_axis_px,
          c.twin.rms_axis_px,
          c.rms_ratio,
          c.real.spatial,
          c.twin.spatial,
          c.real.view,
          c.twin.view,
          ...c.real.radial_px,
        ].map(v),
      );
      await expect(row.getByRole("cell").nth(1)).toHaveText(
        `${residual(c.real.rms_axis_px)} / ${residual(c.twin.rms_axis_px)}`,
      );
    }
    // Both verdicts.
    for (const side of ["real", "twin"] as const) {
      const verdict = report.getByTestId(`verdict-${side}`);
      await expect(verdict.getByTestId("quality-verdict")).toHaveAttribute("data-verdict", fx[side].quality!.verdict);
      expect(await values(verdict.locator("p").first())).toEqual(
        [fx[side].mean_px, fx[side].rms_axis_px, fx[side].max_px].map(v),
      );
    }

    // Every parameter: the estimate and σ, the twin's σ, std and distance.
    await report.getByRole("tab", { name: "Parameters" }).click();
    const params = report.getByTestId("real-params");
    const rows = params.getByRole("row");
    await expect(rows).toHaveCount(fx.estimate.length + 1);
    const twinOf = new Map(fx.versus.params.map((p) => [p.label, p]));
    for (const [i, e] of fx.estimate.entries()) {
      const t = twinOf.get(e.label);
      const row = rows.nth(i + 1);
      await expect(row.getByRole("cell").first()).toHaveText(e.label);
      const shown = await values(row);
      expect(shown.slice(0, 4)).toEqual([v(e.value), v(e.sigma), v(t?.twin_sigma), v(t?.twin_std)]);
      expect(shown.at(-1)).toBe(v(t?.distance_sigma));
      if (t && e.sigma != null && t.twin_sigma != null) {
        expect(shown[4]).toBe(v(e.sigma / t.twin_sigma));
        expect(shown[5]).toBe(v(t.twin_std / t.twin_sigma));
      }
    }

    // Every view of every camera, real and twin.
    await report.getByRole("tab", { name: "Per view" }).click();
    const views = report.getByTestId("real-views");
    await expect(views.getByRole("img", { name: /Residual RMS per view/ })).toBeVisible();
    for (const camera of fx.cameras) {
      if (fx.cameras.length > 1) await choose(page, "Camera", camera);
      const mine = fx.views.filter((x) => x.camera === camera);
      const table = views.getByRole("table");
      await expect(table.getByRole("row")).toHaveCount(mine.length + 1);
      const first = mine[0]!;
      expect((await values(table.getByRole("row").nth(1))).slice(0, 2)).toEqual(
        [first.real?.rms_axis_px, first.twin?.rms_axis_px].map(v),
      );
    }

    // A residual map per camera, real beside twin, an arrow per bin with points.
    await report.getByRole("tab", { name: "Residual maps" }).click();
    for (const m of fx.maps) {
      for (const side of ["real", "twin"] as const) {
        const figure = report.locator(`[data-testid="map-${side}"][data-camera="${m.camera}"]`);
        await expect(figure.locator("g")).toHaveCount(m[side].filter((b) => b.points > 0).length);
      }
    }
  });
}

test("the planner's split-half check runs on the real run, and kept runs show again", async ({ page }) => {
  await openReal(page);
  await twin(page, "kuka_1");
  const planner = page.getByTestId("planner-panel");
  await planner.getByRole("button", { name: "Check the planner" }).click();
  const result = planner.getByTestId("split-half");
  await expect(result).toBeVisible();
  expect((await values(result)).slice(0, 5)).toEqual(
    [SPLIT.planner_mm, SPLIT.real_mm, SPLIT.split_half_mm, SPLIT.planner_exact_robot_mm, SPLIT.ratio].map(v),
  );
  await expect(result.getByRole("row")).toHaveCount(SPLIT.groups.length + 1);
  const asked = await page.evaluate(() => (window as unknown as { __real: { cmd: string }[] }).__real);
  expect(asked.at(-1)).toEqual({
    cmd: "real_split_half",
    run: "/repo/target/studio/real/kuka_1/real",
    random: 8,
    seed: 0,
  });

  // A dataset twinned before: its report read back from the datasets folder.
  await page.evaluate(
    ([ds8]) => {
      const w = window as unknown as Record<string, unknown>;
      const folder = "/repo/target/studio/real/DS8";
      w.__keptReal = [{ name: "DS8", folder, real: true, twin: true, split_half: false, replays: [] }];
      w.__files = {
        [`${folder}/twin/twin_report.json`]: JSON.stringify(ds8),
        [`${folder}/real/config.json`]: JSON.stringify({ version: 2, export: "/data/DS8/calibration.json" }),
      };
    },
    [DS8] as const,
  );
  // The list is read again after a run.
  await planner.getByRole("button", { name: "Check the planner" }).click();
  const kept = page.getByTestId("real-kept");
  await kept.getByRole("button", { name: "DS8" }).click();
  await expect(page.getByTestId("twin-report")).toContainText("DS8");
  await expect(kept).toContainText("shown");
  await expect(planner.getByTestId("split-half")).toHaveCount(0);
});
