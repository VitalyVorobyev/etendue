import { type Page, expect, test } from "@playwright/test";

import { loaded } from "./loaded";

/** Where the selected element's handle is, in page pixels. */
async function handle(page: Page): Promise<[number, number]> {
  const at = await page.locator("[data-gizmo-at]").getAttribute("data-gizmo-at");
  const [x, y] = at!.split(",").map(Number);
  const box = (await page.getByRole("group", { name: "Scene viewport" }).locator("canvas").boundingBox())!;
  return [box.x + x!, box.y + y!];
}

test("the rest of the cell stays in the 3-D view when an element moves, and on undo and redo", async ({ page }) => {
  await loaded(page);
  const id = page.getByRole("textbox", { name: "Id" });
  await page.getByRole("treeitem", { name: /board/ }).click();
  await expect(id).toHaveValue("board");
  await expect(page.locator("[data-gizmo-at]")).toHaveCount(1);
  const [x, y] = await handle(page);

  // Select the camera, click the board in the view: only an element that is drawn is picked.
  const camera = page.getByRole("treeitem", { name: /cam_left/ });
  const boardIsThere = async () => {
    await camera.click();
    await expect(id).toHaveValue("cam_left");
    await expect.poll(async () => (await handle(page))[0]).not.toBeCloseTo(x, 0);
    await page.mouse.click(x, y);
    await expect(id).toHaveValue("board");
    await camera.click();
    await expect(id).toHaveValue("cam_left");
  };
  await boardIsThere();

  const thumb = page.getByTestId("pose-x").getByRole("slider");
  const box = (await thumb.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 20, box.y + box.height / 2, { steps: 4 });
  await page.mouse.up();
  await expect(page.getByRole("button", { name: "Undo move cam_left" })).toBeEnabled();
  await boardIsThere();
  await page.getByRole("button", { name: "Undo move cam_left" }).click();
  await boardIsThere();
  await page.getByRole("button", { name: "Redo move cam_left" }).click();
  await boardIsThere();
});
