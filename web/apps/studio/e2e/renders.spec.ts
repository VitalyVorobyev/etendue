/**
 * Gate G23.1 (P23): re-renders no wider than what moves. Components that call `countRender`
 * (`src/state/renders.ts`) are counted while the playhead plays for 3 s in Setup, Motion and
 * Images, and while the Optics workspace's focus slider is dragged for 2 s. The counts go to
 * docs/measurements/p23_studio_gaps.md.
 *
 * Limits: playback re-renders the panes that show the playhead (the 3-D view draws through the
 * frame tree, not React; the camera views, the Inspector's and the program's readouts) and
 * nothing else; the App and the header at most at the play/pause toggles (and, in Motion, when
 * the step at the playhead changes). A slider drag in Optics re-renders the Optics panes only.
 * Each case writes `target/e2e/renders/<case>.json`.
 */

import { mkdirSync, writeFileSync } from "node:fs";

import { type Page, expect, test } from "@playwright/test";

import { ROOT } from "./global-setup";

type Counts = Record<string, number>;

async function counted(page: Page, run: () => Promise<void>): Promise<Counts> {
  await page.evaluate(() => {
    (window as unknown as { __etendueRenders: Counts }).__etendueRenders = {};
  });
  await run();
  return page.evaluate(() => ({ ...(window as unknown as { __etendueRenders: Counts }).__etendueRenders }));
}

async function play(page: Page, ms: number): Promise<void> {
  await page.getByRole("button", { name: "Play" }).click();
  await page.waitForTimeout(ms);
  await page.getByRole("button", { name: "Pause" }).click();
  await page.waitForTimeout(100);
}

function record(name: string, counts: Counts): void {
  mkdirSync(`${ROOT}target/e2e/renders`, { recursive: true });
  writeFileSync(`${ROOT}target/e2e/renders/${name}.json`, `${JSON.stringify(counts, null, 2)}\n`);
  console.log(name, JSON.stringify(counts));
}

test.beforeEach(async ({ page }) => {
  await page.addInitScript(() => {
    (window as unknown as { __etendueRenders: Counts }).__etendueRenders = {};
  });
});

for (const mode of ["Setup", "Motion", "Images"] as const) {
  test(`G23.1: playback in ${mode} re-renders only what shows the playhead`, async ({ page }) => {
    await page.goto("/?example=closed_loop_ur5e");
    await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
    await page
      .getByRole("navigation", { name: "Workspaces" })
      .getByRole("button", { name: "Scene", exact: true })
      .click();
    if (mode === "Setup") await page.getByRole("treeitem", { name: /cam_left/ }).click();
    if (mode === "Motion") await page.getByRole("button", { name: "Motion" }).click();
    if (mode === "Images") await page.getByRole("button", { name: "Camera Views" }).click();
    await page.waitForTimeout(500);
    const counts = await counted(page, () => play(page, 3000));
    record(`playback_${mode.toLowerCase()}`, counts);
    // The play and pause toggles; in Motion also the step at the playhead (48 steps over the
    // scenario's ~50 s, so at most a handful in 3 s at 1×).
    const shell = mode === "Motion" ? 12 : 3;
    for (const pane of ["App", "Header"]) expect.soft(counts[pane] ?? 0, pane).toBeLessThanOrEqual(shell);
    expect.soft(counts.Viewport ?? 0, "Viewport").toBeLessThanOrEqual(shell);
    expect.soft(counts.Navigator ?? 0, "Navigator").toBeLessThanOrEqual(3);
  });
}

test("G23.1: an Optics slider drag re-renders the Optics panes only", async ({ page }) => {
  await page.goto("/?example=rig3_laser_ur5e");
  await expect(page.getByRole("treeitem", { name: /rig_cam0/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Head Designer" }).click();
  await expect(page.getByTestId("section-view")).toBeVisible();
  await page.waitForTimeout(500);
  const thumb = page.getByTestId("focus").getByRole("slider");
  const box = (await thumb.boundingBox())!;
  const [x0, y0] = [box.x + box.width / 2, box.y + box.height / 2];
  const counts = await counted(page, async () => {
    await page.mouse.move(x0, y0);
    await page.mouse.down();
    for (let i = 0; i < 40; i++) {
      await page.mouse.move(x0 + 30 * Math.sin((2 * Math.PI * i) / 40), y0);
      await page.waitForTimeout(40);
    }
    await page.mouse.up();
    await page.waitForTimeout(100);
  });
  record("optics_drag", counts);
  expect.soft(counts.OpticsForm ?? 0, "the form follows the drag").toBeGreaterThan(5);
  for (const pane of ["App", "Header", "Viewport", "Navigator", "Inspector"]) {
    expect.soft(counts[pane] ?? 0, pane).toBe(0);
  }
});
