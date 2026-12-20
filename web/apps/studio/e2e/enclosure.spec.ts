import { type Page, expect, test } from "@playwright/test";

test("a cell with an enclosure is solved: the meter, Reflections and the tiles count its walls", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/?example=white_cell_ur5e");
  await expect(page.getByRole("treeitem", { name: /card/ })).toBeVisible({ timeout: 30_000 });
  // The strips face the ceiling: the card has only the walls' light, which the meter now counts.
  const exposure = page.getByTestId("exposure");
  await expect(exposure.getByTestId("auto-exposure")).toHaveAttribute("data-walls", /\d/, { timeout: 30_000 });
  await expect(exposure.getByTestId("no-light")).toHaveCount(0);
  await page.screenshot({ path: test.info().outputPath("cell-walls-lit.png") });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  // At the first capture the camera's tile reads the card's irradiance, all of it from the walls.
  await page.getByRole("button", { name: "Next marker" }).click();
  const badge = page.getByTestId("observations").getByTestId("light-badge-cam");
  await expect(badge).toContainText(/E \d+(\.\d+)? W\/m² · walls 100 %/, { timeout: 30_000 });
  await page.getByText("Reflections", { exact: true }).first().click();
  const strip = page.getByTestId("glare-strip");
  await expect(strip).toContainText("ignores inter-reflections and lens flare");
  await expect(strip.getByTestId("glare-walls-note")).toContainText("walls counted as an empty cell");
  await expect(strip).not.toContainText("not judged");
  // The walls' veil costs the card's cover contrast: below the print's own.
  const glare = page.getByTestId("observations").getByTestId("glare-badge-cam");
  await expect(glare).toHaveAttribute("data-contrast", /\d/, { timeout: 30_000 });
  const contrast = Number(await glare.getAttribute("data-contrast"));
  expect(contrast).toBeGreaterThan(2);
  expect(contrast).toBeLessThan(25);
  expect(errors).toEqual([]);
});

const STAND = "/repo/examples/white_cell_ur5e/meshes/stand.glb";

/** Open the white cell, then Simulate; the pathname's responses to `STAND` are kept in `fetched`. */
async function openBoth(page: Page, fetched: number[]): Promise<string[]> {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("response", (r) => {
    if (new URL(r.url()).pathname === STAND) fetched.push(r.status());
  });
  await page.goto("/?example=white_cell_ur5e");
  await expect(page.getByRole("treeitem", { name: /stand/ })).toBeVisible({ timeout: 30_000 });
  await expect.poll(() => fetched.length).toBeGreaterThan(0);
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await expect(page.getByRole("group", { name: "Scene viewport" }).locator("canvas")).toBeVisible();
  return errors;
}

test("a part's mesh is fetched for the 3-D view, in Scene and Simulate", async ({ page }) => {
  const fetched: number[] = [];
  const errors = await openBoth(page, fetched);
  expect(fetched).toContain(200);
  expect(errors).toEqual([]);
});

test("a part whose mesh does not load keeps its axes, without an error", async ({ page }) => {
  await page.route(`**${STAND}`, (route) => route.fulfill({ status: 404, body: "" }));
  const fetched: number[] = [];
  const errors = await openBoth(page, fetched);
  // Asked for once per URL (the mesh cache keeps the failure; the loader tries once more to say why).
  expect(fetched.length).toBeLessThanOrEqual(2);
  expect(fetched.every((status) => status === 404)).toBe(true);
  expect(errors).toEqual([]);
});

test("the cell is selectable and its floor and a part's reflectance edit in the inspector", async ({ page }) => {
  const errors: string[] = [];
  page.on("pageerror", (e) => errors.push(e.message));
  await page.goto("/?example=white_cell_ur5e");
  await expect(page.getByRole("treeitem", { name: /stand/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("treeitem", { name: /cell/ }).first().click();
  const surfaces = page.getByTestId("enclosure-surfaces");
  await expect(surfaces).toContainText("ρ 0.90");
  // The example's floor is white: no face differs.
  await expect(surfaces).not.toContainText("differ");
  await page.screenshot({ path: test.info().outputPath("cell-white-floor.png") });

  // The floor made open, undone; then matte with its own reflectance.
  const floor = surfaces.getByRole("combobox", { name: "floor surface" });
  await floor.click();
  await page.getByRole("option", { name: "open" }).click();
  await expect(surfaces).toContainText("1 differ");
  await page.getByRole("button", { name: /^Undo/ }).click();
  await expect(surfaces).not.toContainText("differ");
  await floor.click();
  await page.getByRole("option", { name: "matte, own ρ" }).click();
  await expect(surfaces).toContainText("1 differ");
  await expect(surfaces.getByRole("spinbutton", { name: "floor ρ value" })).toHaveValue(/0\.9/);

  // A part's reflectance, then back to the default grey.
  await page.getByRole("treeitem", { name: /stand/ }).click();
  const part = page.getByTestId("part-surface");
  await expect(part).toContainText("ρ 0.50");
  await part.getByRole("button", { name: "Use the default grey" }).click();
  await expect(part).toContainText("default grey");
  expect(errors).toEqual([]);
});
