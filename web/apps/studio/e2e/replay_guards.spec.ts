/**
 * What a replay must not do to anything else (P24e), against the mocked shell: a replay in flight
 * blocks the runs that would rewrite its dataset and stays with its dataset when another is
 * shown; a name is checked as the shell checks it and, matching a kept replay, says it replaces
 * it; a replay's cell is not saved into a replay's folder by default; and the real run's σ sits
 * beside the replay's errors when the dataset was twinned.
 */

import { readFileSync } from "node:fs";

import { type Page, expect, test } from "@playwright/test";

import { DATASETS, REPORT, openReal, replayView } from "./replayShell";

const finish = (page: Page) =>
  page.evaluate(() => (window as unknown as { __finishReplay: () => void }).__finishReplay());

test("a replay in flight blocks the runs on its dataset and stays with it", async ({ page }) => {
  await openReal(page, { rig: "kuka_1" });
  await replayView(page, "kuka_1");
  const panel = page.getByTestId("replay-panel");
  await panel.getByTestId("replay-kept").getByRole("button", { name: "table" }).click();
  await expect(page.getByTestId("replay-report")).toBeVisible();
  await panel.getByRole("textbox", { name: "Replay name" }).fill("second");
  await panel.getByRole("button", { name: "Replay", exact: true }).click();
  await expect(panel.getByTestId("replay-progress")).toBeVisible();

  // The Twin view: calibrating, twinning or checking the planner on kuka_1 waits for the replay.
  await page.getByRole("radio", { name: "Twin" }).click();
  const real = page.getByTestId("real-panel");
  await page.getByRole("combobox", { name: "Dataset", exact: true }).click();
  await page.getByRole("option", { name: /^kuka_1/ }).click();
  await expect(real.getByRole("button", { name: "Twin", exact: true })).toBeDisabled();
  await expect(real.getByTestId("real-blocked")).toHaveText("A replay of this dataset is in flight.");
  const planner = page.getByTestId("planner-panel");
  await expect(planner.getByRole("button", { name: "Check the planner" })).toBeDisabled();
  await expect(planner.getByTestId("planner-blocked")).toHaveText("A replay of this dataset is in flight.");
  // Another dataset is not blocked.
  await page.getByRole("combobox", { name: "Dataset", exact: true }).click();
  await page.getByRole("option", { name: /^DS8/ }).click();
  await expect(real.getByRole("button", { name: "Twin", exact: true })).toBeEnabled();

  // Another dataset shown: none of kuka_1's replay beside it, its own replays blocked meanwhile.
  await page.getByTestId("real-kept").getByRole("button", { name: "demo_cam" }).click();
  await page.getByRole("radio", { name: "Replay", exact: true }).click();
  await expect(panel.getByTestId("replay-run")).toContainText("demo_cam");
  await expect(panel.getByTestId("replay-progress")).toHaveCount(0);
  await expect(panel.getByTestId("replay-blocked")).toHaveText("A replay of kuka_1 is in flight.");
  await expect(page.getByTestId("replay-report")).toHaveCount(0);
  await expect(page.getByTestId("replay-images")).toHaveCount(0);

  // Back to kuka_1: its replay is still running, and ends there.
  await page.getByRole("radio", { name: "Twin" }).click();
  await page.getByTestId("real-kept").getByRole("button", { name: "kuka_1" }).click();
  await page.getByRole("radio", { name: "Replay", exact: true }).click();
  await expect(panel.getByTestId("replay-progress")).toContainText("Replaying second");
  await finish(page);
  await expect(page.getByTestId("replay-report")).toBeVisible();
  await expect(page.getByTestId("replay-images")).toBeVisible();
});

test("a name is checked as the shell checks it, and a kept one's says it replaces it", async ({ page }) => {
  await openReal(page);
  await replayView(page, "demo_rig");
  const panel = page.getByTestId("replay-panel");
  const name = panel.getByRole("textbox", { name: "Replay name" });
  const replay = panel.getByRole("button", { name: "Replay", exact: true });
  for (const [bad, why] of [
    ["trailing.", "neither starting nor ending with a dot"],
    ["con", "CON is a device name on Windows."],
    ["LPT3.json", "LPT3 is a device name on Windows."],
  ] as const) {
    await name.fill(bad);
    await expect(panel.getByRole("alert")).toContainText(why);
    await expect(replay).toBeDisabled();
  }
  await name.fill("fresh");
  await expect(panel.getByTestId("replay-replaces")).toHaveCount(0);
  // The kept replay `table`, in another case: the same folder.
  await name.fill("TABLE");
  await expect(panel.getByTestId("replay-replaces")).toContainText("table");
  await replay.click();
  await finish(page);
  const asked = await page.evaluate(() => (window as unknown as { __replays: { name: string }[] }).__replays);
  expect(asked.map((r) => r.name)).toEqual(["table"]);
  await expect(page.getByTestId("replay-report")).toContainText("table");
});

test("a replay's cell is saved beside its dataset by default, not into the replay", async ({ page }) => {
  await openReal(page);
  await replayView(page, "demo_rig");
  await page.getByTestId("replay-kept").getByRole("button", { name: "table" }).click();
  await page.getByTestId("replay-report").getByRole("button", { name: "Edit its cell" }).click();
  await expect(page.getByTestId("cell-origin")).toHaveText("cell.json");
  await page.getByTestId("replay-panel").getByRole("button", { name: "Save cell…" }).click();
  const dialogs = await page.evaluate(() => (window as unknown as { __saveDialogs: { dir: string }[] }).__saveDialogs);
  expect(dialogs.map((d) => d.dir)).toEqual([`${DATASETS}/demo_rig`]);
});

test("the real run's σ sits beside the replay's errors when the dataset was twinned", async ({ page }) => {
  // A twin of the replayed run: its parameters named by the replay's cameras, its dataset named
  // otherwise (as a picked dataset's manifest path is), which does not keep it from matching.
  const ds8 = readFileSync(new URL("./fixtures/real_twin_DS8.json", import.meta.url), "utf8");
  const twin = JSON.parse(ds8.replaceAll('"camera0 ', '"cam0 ').replaceAll('"camera1 ', '"cam1 ')) as {
    dataset: string;
    estimate: { label: string; sigma: number | null }[];
  };
  twin.dataset = "/data/somewhere/dataset.toml";
  await openReal(page, { twin });
  await replayView(page, "demo_rig", twin.dataset);
  await page.getByTestId("replay-kept").getByRole("button", { name: "table" }).click();
  const cameras = page.getByTestId("replay-cameras");
  await expect(cameras).toBeVisible();
  for (const camera of REPORT.calibration!.cameras.map((c) => c.camera)) {
    const row = cameras.locator(`tr[data-camera="${camera}"]`);
    const values = await row.locator("[data-value]").evaluateAll((els) => els.map((e) => e.getAttribute("data-value")));
    const sigma = (n: string) => String(twin.estimate.find((e) => e.label === `${camera} ${n}`)!.sigma);
    // fx and its σ, fy and its σ, …
    expect([values[1], values[3], values[5], values[7]]).toEqual(["fx", "fy", "cx", "cy"].map(sigma));
  }
  await expect(page.getByText("Twin the dataset to see the real run's σ")).toHaveCount(0);
});
