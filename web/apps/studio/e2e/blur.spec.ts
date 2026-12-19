import { expect, test } from "@playwright/test";

/** P29: a camera's blur set in the Simulate panel and previewed over its image, with the kernel's own maths (wasm). */
test("a tilted camera's blur is switched on, previewed and follows the f-number", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/?example=laser_scheimpflug_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByTestId("simulate-fold-blur").locator("summary").click();
  const fold = page.getByTestId("blur-fold");

  // Off by default: the example's cameras state no optics and its document names no blur.
  await expect(fold).toContainText("images stay sharp");
  await expect(page.getByTestId("blur-map")).toHaveCount(0);

  // On: optics are seeded from the pinhole and its tilt; the map, its legend and the focus line appear.
  await fold.getByRole("switch", { name: /Blur cam_left/ }).click();
  const map = page.getByTestId("blur-map");
  await expect(map).toBeVisible();
  await expect(page.getByTestId("blur-focus-line")).toBeVisible();
  const max = async () => Number(await page.getByTestId("blur-legend-max").textContent());
  await expect.poll(max).toBeGreaterThan(0);
  const before = await max();
  await expect(page.getByTestId("blur-paper-range")).toContainText(
    /on the paper: [\d.]+ – [\d.]+ px|none of the paper/,
  );
  await expect(fold).toContainText("renders started from the studio this session");
  const min = Number(await page.getByTestId("blur-legend-min").textContent());
  expect(before).toBeGreaterThan(min);

  // A wider aperture (a smaller f-number) blurs more.
  const f = page.getByTestId("setting-f-number").getByRole("spinbutton");
  await f.fill("1.4");
  await f.press("Enter");
  await expect.poll(max).toBeGreaterThan(before);

  // The kernel at a pixel on the paper, pinned by a click.
  await expect(page.getByTestId("blur-paper-edge")).toBeVisible();
  await page.getByTestId("blur-focus-line").evaluate((el) => el.scrollIntoView({ block: "center" }));
  await page.getByTestId("blur-canvas").click({ position: { x: 100, y: 60 } });
  const kernel = page.getByTestId("blur-kernel");
  await expect(kernel).toContainText("σ total");
  await expect(kernel.getByTestId("blur-kernel-outline")).toBeVisible();
  await fold.screenshot({ path: test.info().outputPath("blur-preview.png") });

  // Off again: sharp, and the map goes.
  await fold.getByRole("switch", { name: /Blur cam_left/ }).click();
  await expect(page.getByTestId("blur-map")).toHaveCount(0);
  expect(errors).toEqual([]);
});
