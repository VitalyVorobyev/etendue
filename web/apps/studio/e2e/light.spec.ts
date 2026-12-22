/**
 * The Cell workspace's Predicted section against the mocked shell (`./shell`): the score asked again
 * as the cell changes, what is said when there is none, and a suggested light applied and undone.
 * The prediction itself is tested in Rust (`etendue-light`, the shell's `light` module).
 */

import { type Page, expect, test } from "@playwright/test";

import { cellTab } from "./loaded";
import { installShell } from "./shell";

type W = Record<string, unknown>;

const SCORE = {
  whole: 1000,
  found: 659,
  share: 0.659,
  views: 36,
  views_lost: 22,
  noise_px: 0.0162,
  white_dn: 68,
  black_dn: 16,
  veil_dn: 0,
  contrast: 0.63,
  blur_px: 2.8,
  saturated: 0,
  mirrored_views: 36,
  veil_step_views: 2,
  veil_step_share: 0.51,
  radiant_power_w: 13,
  captures: [
    { id: "a", whole: 600, found: 500 },
    { id: "b", whole: 400, found: 159 },
  ],
  cameras: [{ id: "cam", whole: 1000, found: 659 }],
  by_view: [
    { capture: 0, camera: 0, whole: 600, found: 500, white_dn: 70, black_dn: 16, veil_dn: 0, blur_px: 2.7 },
    { capture: 1, camera: 0, whole: 400, found: 159, white_dn: 60, black_dn: 14, veil_dn: 0, blur_px: 3.1 },
  ],
  light_maps: [0, 1].map((k) => ({
    size: [3, 2],
    extent_m: [0.3, 0.2],
    irradiance: [10, 20, 30, 20, 30, 40 + 10 * k],
  })),
  outside_validated: [],
  notes: ["only target `board` is scored"],
};

const SUGGESTED = {
  present: SCORE,
  tried: 640,
  suggestions: [
    {
      lights: [
        {
          id: "light_1",
          parent: "world",
          parent_se3_self: { rotation: [0, 0, 0, 1], translation: [0.4, 0, 0.01] },
          power_w: 19.9,
          color: [1, 1, 1],
          shape: { type: "annulus", inner_radius_m: 0.193, outer_radius_m: 0.25 },
        },
      ],
      score: { ...SCORE, share: 0.685, noise_px: 0.0084 },
      share_range: [0.679, 0.685],
      better: true,
    },
  ],
};

async function openCell(page: Page, score: unknown, suggestions: unknown = SUGGESTED): Promise<void> {
  await installShell(page);
  await page.addInitScript(
    ([s, found]) => {
      const w = window as unknown as W;
      w.__score = s;
      w.__suggestions = found;
    },
    [score, suggestions] as const,
  );
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await cellTab(page, "Camera image");
}

const asked = (page: Page) => page.evaluate(() => ((window as unknown as W).__scores ?? []) as W[]);

test("predicts the open cell, and says what limits it", async ({ page }) => {
  await openCell(page, SCORE);
  const predicted = page.getByTestId("predicted");
  await expect(predicted.getByTestId("predicted-found")).toContainText("65.9 %", { timeout: 20_000 });
  await expect(predicted.getByTestId("predicted-found")).toContainText("659 of 1000");
  await expect(predicted.getByTestId("predicted-weakest")).toContainText("capture 2 of 2");
  await expect(predicted.getByTestId("predicted-limit")).toContainText("mirrored in the target");
  await expect(predicted.getByTestId("predicted-captures").locator("div")).toHaveCount(2);
  await predicted.getByText("Each camera at capture 1").click();
  await expect(predicted.getByTestId("predicted-views").locator("tbody tr")).toHaveText(["cam83 %701602.7"]);
  await predicted.getByText("Light on the target at capture 1").click();
  await expect(predicted.getByTestId("light-map").locator("rect")).toHaveCount(6);
  await expect(predicted.getByTestId("light-map")).toContainText("25 % of the brightest");
  expect((await asked(page))[0]).toMatchObject({ photometric: {} });
});

test("says why a cell has no prediction", async ({ page }) => {
  await openCell(page, null);
  const predicted = page.getByTestId("predicted");
  await expect(predicted.getByTestId("predicted-blocked")).toContainText("coded ring grids only", { timeout: 20_000 });
  await expect(page.getByTestId("suggest")).toHaveCount(0);
});

test("suggests lights, applied as one edit that undoes", async ({ page }) => {
  await openCell(page, SCORE);
  const suggest = page.getByTestId("suggest");
  await expect(suggest).toBeVisible({ timeout: 20_000 });
  const before = (await asked(page)).length;
  await suggest.getByRole("button", { name: "Suggest lighting" }).click();
  await expect(suggest.getByRole("button", { name: "Stop" })).toBeVisible();
  await page.evaluate(() => ((window as unknown as W).__finishSearch as () => void)());
  const row = suggest.getByTestId("suggestion");
  await expect(row).toContainText("68.5 %");
  await expect(row).toContainText("+2.6 points");
  await expect(row).toContainText("Ring table, 193 mm to 250 mm radius, 19.9 W");
  const search = await page.evaluate(() => ((window as unknown as W).__searches as W[])[0]);
  expect(search).toMatchObject({ options: { max_lights: 4, max_power_w: null, clear_radius_m: 0.15 } });

  await row.getByRole("button", { name: "Apply" }).click();
  await expect(page.getByRole("treeitem", { name: /light_1/ })).toBeVisible();
  // The new light is scored, and the suggestion still stands.
  await expect.poll(async () => (await asked(page)).length).toBeGreaterThan(before);
  const last = (await asked(page)).at(-1) as { scene: { lights: { id: string }[] } };
  expect(last.scene.lights.map((l) => l.id)).toEqual(["light_1"]);
  await expect(row.getByRole("button", { name: "Apply" })).toBeEnabled();
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByRole("treeitem", { name: /light_1/ })).toHaveCount(0);
});

test("says when no better light was found", async ({ page }) => {
  await openCell(page, SCORE, { ...SUGGESTED, suggestions: [] });
  const suggest = page.getByTestId("suggest");
  await suggest.getByRole("button", { name: "Suggest lighting" }).click({ timeout: 20_000 });
  await page.evaluate(() => ((window as unknown as W).__finishSearch as () => void)());
  await expect(suggest.getByTestId("suggest-nothing")).toContainText("No clearly better light was found");
});
