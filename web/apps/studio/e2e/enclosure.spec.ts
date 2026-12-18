import { expect, test } from "@playwright/test";

test("a cell with an enclosure opens, and Reflections says its walls are not judged", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/?example=white_cell_ur5e");
  await expect(page.getByRole("treeitem", { name: /card/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByText("Reflections", { exact: true }).first().click();
  const strip = page.getByTestId("glare-strip");
  await expect(strip).toContainText("ignores inter-reflections and lens flare");
  await expect(strip).toContainText("the enclosure's walls are not judged");
  expect(errors).toEqual([]);
});
