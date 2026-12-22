import { type Page, expect } from "@playwright/test";

/** Open the default example (eye-in-hand) and wait until its tree shows `camera`. */
export async function loaded(page: Page, camera = "cam_left") {
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: new RegExp(camera) })).toBeVisible({ timeout: 30_000 });
}

/** Go to a workspace through the navigation rail. */
export async function workspace(page: Page, name: "Projects" | "Library" | "Cell" | "Evaluate") {
  await page.getByRole("navigation", { name: "Workspaces" }).getByRole("button", { name, exact: true }).click();
}

/** The Cell workspace's right side: the selected element, or how the cameras' image is made. */
export async function cellTab(page: Page, name: "Element" | "Camera image") {
  await page.getByTestId("cell-tabs").getByRole("radio", { name }).click();
}
