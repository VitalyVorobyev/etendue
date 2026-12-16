/**
 * Gate G23.2 (P23): the Optics and Rigs workspaces' designs are drafts kept per project in local
 * storage. An edited head and rig survive a reload, and a stored draft that no longer has the
 * shape of a design is dropped for the project's own.
 */

import { expect, test } from "@playwright/test";

test("G23.2: Optics and Rigs drafts survive a reload", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });

  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Head Designer" }).click();
  const head = page.getByRole("textbox", { name: "Design name" });
  await expect(head).toBeVisible();
  const projectHead = await head.inputValue();
  await head.fill("draft head");
  const focus = page.getByTestId("focus").getByRole("spinbutton");
  const focusBefore = await focus.inputValue();
  await focus.fill(String(Number(focusBefore) + 25));
  await focus.press("Enter");
  const focusEdited = await focus.inputValue();
  expect(focusEdited).not.toBe(focusBefore);

  await page.getByRole("radio", { name: "Rig Designer" }).click();
  const rig = page.getByRole("textbox", { name: "Rig name" });
  await expect(rig).toBeVisible();
  await rig.fill("draft rig");
  await page.waitForTimeout(400);

  await page.reload();
  await expect(page.getByRole("textbox", { name: "Rig name" })).toHaveValue("draft rig", { timeout: 30_000 });
  await page.getByRole("radio", { name: "Head Designer" }).click();
  await expect(page.getByRole("textbox", { name: "Design name" })).toHaveValue("draft head");
  await expect(page.getByTestId("focus").getByRole("spinbutton")).toHaveValue(focusEdited);

  // A draft of another shape (an older studio's) is dropped: the project's head shows.
  await page.evaluate(() => {
    for (const key of Object.keys(localStorage)) {
      if (key.startsWith("etendue-studio:draft:head:")) localStorage.setItem(key, JSON.stringify({ name: "old" }));
    }
  });
  await page.reload();
  await expect(page.getByRole("textbox", { name: "Design name" })).toHaveValue(projectHead, { timeout: 30_000 });
});
