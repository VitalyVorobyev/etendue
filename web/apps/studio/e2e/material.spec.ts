/**
 * The material view: how a target's surface reflects, opened from its Surface section. The model is
 * tested in Rust (`etendue_core::radiometry::material`); here, that the controls reach it.
 */

import { expect, test } from "@playwright/test";

test.use({ actionTimeout: 8_000 });

test("shows the glare, and crossed films clear it", async ({ page }) => {
  await page.goto("/?example=ringgrid_cover_ur5e");
  const board = page.getByRole("treeitem", { name: /board/ });
  await expect(board).toBeVisible({ timeout: 30_000 });
  await board.click();
  await page.getByRole("button", { name: "See how it reflects" }).click();
  const view = page.getByTestId("material-view");
  const figures = view.getByTestId("material-figures");
  await expect(figures).toContainText("Contrast", { timeout: 20_000 });
  const contrast = async () => Number(/Contrast\s*(\d+)/.exec(await figures.innerText())?.[1]);
  const glare = await contrast();

  await view.getByRole("switch", { name: "On the light" }).click();
  await view.getByRole("switch", { name: "On the camera" }).click();
  await expect.poll(contrast).toBeGreaterThan(glare + 20);
  await expect(view.getByTestId("film-table").locator("tbody tr")).toHaveCount(3);
  await page.waitForTimeout(1500);

  // Away from the mirror direction the print shows without films.
  await view.getByRole("switch", { name: "On the light" }).click();
  await view.getByRole("switch", { name: "On the camera" }).click();
  await expect.poll(contrast).toBe(glare);
  await view.getByRole("slider", { name: "Camera angle" }).press("End");
  await expect.poll(contrast).toBeGreaterThan(glare + 20);

  // The surface's settings are the target's: a change here is an edit of the cell.
  await view.getByLabel("Black reflectance (diffuse), at most the white").fill("0.2");
  await view.getByLabel("Black reflectance (diffuse), at most the white").press("Enter");
  await page.keyboard.press("Escape");
  await expect(view).toHaveCount(0);
  await page.getByText("Hardware specs").click();
  await expect(page.getByLabel("Black reflectance (diffuse), at most the white")).toHaveValue("0.200");
  await page.getByRole("button", { name: "Undo" }).click();
  await expect(page.getByLabel("Black reflectance (diffuse), at most the white")).not.toHaveValue("0.200");
});
