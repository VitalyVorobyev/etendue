/**
 * The Cell workspace's editors: a light's kind and sizes, an enclosure added, resized and removed,
 * and a robot's surface. Every edit goes through the kernel, which refuses an invalid scene.
 */

import { type Page, expect, test } from "@playwright/test";

import { loaded } from "./loaded";

async function add(page: Page, item: string) {
  await page.getByRole("button", { name: "Add to the scene" }).click();
  await page.getByRole("menuitem", { name: item, exact: true }).click();
}

async function shape(page: Page, name: string) {
  await page.getByRole("combobox", { name: "Light shape" }).click();
  await page.getByRole("option", { name }).click();
}

test("a light becomes a spot, a panel and a ring with soft edges, its sizes to edit", async ({ page }) => {
  await loaded(page);
  await add(page, "Light");
  const inspector = page.getByTestId("inspector");
  // What is tried most is open, not folded away.
  await expect(inspector.getByRole("spinbutton", { name: "radius value" })).toBeVisible();
  await shape(page, "Spot");
  await expect(inspector.getByRole("spinbutton", { name: "cone value" })).toHaveValue(/^60/);
  await shape(page, "Rectangular panel");
  const width = inspector.getByRole("spinbutton", { name: "width value" });
  await width.fill("300");
  await width.press("Enter");
  await expect(inspector).toContainText("panel 300 × 200 mm");
  await shape(page, "Flat ring or disc");
  await expect(inspector).toContainText("annulus 0–150 mm");
  // Soft edges wider than the ring are held to its width, so the scene stays valid.
  const soft = inspector.getByRole("spinbutton", { name: "soft out value" });
  await soft.fill("400");
  await soft.press("Enter");
  await expect(soft).toHaveValue(/^150/);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await page.getByRole("button", { name: /^Undo/ }).click();
  await expect(soft).toHaveValue(/^0/);
});

test("a panel wears a polarising film that turns, and a bulb takes it off", async ({ page }) => {
  await loaded(page);
  await add(page, "Light");
  const inspector = page.getByTestId("inspector");
  const film = inspector.getByRole("combobox", { name: "Polarising film" });
  await expect(film).toHaveCount(0);
  await shape(page, "Rectangular panel");
  await film.click();
  await page.getByRole("option", { name: "Linear film" }).click();
  const angle = inspector.getByRole("spinbutton", { name: "film angle value" });
  await angle.fill("45");
  await angle.press("Enter");
  await expect(angle).toHaveValue(/^45/);
  await expect(page.getByRole("alert")).toHaveCount(0);
  await shape(page, "Point or bulb");
  await expect(page.getByRole("alert")).toHaveCount(0);
  await shape(page, "Rectangular panel");
  await expect(film).toHaveText(/None/);
});

test("a white box is added, resized, moved and removed; a robot gets its own reflectance", async ({ page }) => {
  await loaded(page);
  await add(page, "Enclosure (white box)");
  const node = page.getByRole("treeitem", { name: /^enclosure/ });
  await expect(node).toBeVisible();
  const size = page.getByTestId("enclosure-size");
  const height = size.getByRole("spinbutton", { name: "height value" });
  await height.fill("1500");
  await height.press("Enter");
  await expect(size).toContainText("2000 × 2000 × 1500 mm");
  // It stands in the frame tree like any element: its placement is editable.
  await expect(page.getByTestId("placement").getByRole("combobox", { name: "Parent frame" })).toBeVisible();
  await page.getByRole("button", { name: /^Remove/ }).click();
  await expect(node).toHaveCount(0);

  await page.getByRole("treeitem", { name: /^ur5e/ }).click();
  const surface = page.getByTestId("robot-surface");
  await expect(surface).toContainText("default grey");
  const rho = surface.getByRole("spinbutton", { name: "ρ value" });
  await rho.fill("0.2");
  await rho.press("Enter");
  await expect(surface).toContainText("ρ 0.20");
  await surface.getByRole("button", { name: "Use the default grey" }).click();
  await expect(surface).toContainText("default grey");
});
