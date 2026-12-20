import { type Page, expect } from "@playwright/test";

/** Open the default example (eye-in-hand) and wait until its tree shows `camera`. */
export async function loaded(page: Page, camera = "cam_left") {
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: new RegExp(camera) })).toBeVisible({ timeout: 30_000 });
}
