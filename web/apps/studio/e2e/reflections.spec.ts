import { expect, test } from "@playwright/test";

import { workspace } from "./loaded";

test("Reflections shows where the light mirrors in the cover, and the worst capture", async ({ page }) => {
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await workspace(page, "Evaluate");
  const wall = page.getByTestId("observations");
  // The chip is in the controls panel's View fold, the summary in its Results fold.
  const panel = page.getByTestId("simulate-panel");
  await expect(panel.getByTestId("glare-strip")).toHaveCount(0);
  await panel.getByText("Reflections", { exact: true }).click();
  const strip = panel.getByTestId("glare-strip");
  await expect(strip).toContainText("ignores inter-reflections and lens flare");
  // Over every capture: the shares of views passing each tier, and the worst view.
  await expect(strip.getByTestId("glare-contrast")).toContainText("%", { timeout: 30_000 });
  await expect(strip).toContainText(/of \d+ views/);
  const worst = strip.getByTestId("glare-worst");
  await expect(worst).toContainText(/worst \S+ · \S+ · C \d+\.\d\d/);
  // A click moves the timeline to that capture; there the camera's tile gives its contrast.
  const [camera, , contrast] = (await worst.innerText()).replace("worst ", "").split(" · ");
  await page.getByRole("button", { name: "Jump to start" }).click();
  const position = page.getByText(/^\d+\/\d+$/);
  const before = await position.textContent();
  await worst.click();
  await expect(position).not.toHaveText(before!);
  await expect(wall.getByTestId(`glare-badge-${camera}`)).toContainText(contrast!);
  // Off again: nothing of it is left on the wall.
  await panel.getByText("Reflections", { exact: true }).first().click();
  await expect(panel.getByTestId("glare-strip")).toHaveCount(0);
  await expect(wall.getByTestId(`glare-badge-${camera}`)).toHaveCount(0);
});
