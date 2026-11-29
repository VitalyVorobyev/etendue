/**
 * The desktop app's `etendue export` and `etendue project check` (File menu), against the mocked
 * shell (`./shell`): what the studio sends and how it shows the answer. The commands themselves
 * are tested in Rust (`src-tauri/src/tools.rs`: the export byte for byte against the CLI's). In a
 * browser the menu leaves both out.
 */

import { expect, test } from "@playwright/test";

import { installShell } from "./shell";

test("exports the motion to a folder as etendue export does", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Motion to a folder (as etendue export)…" }).click();
  // The mocked dialog picks /proj; the toast lists the four files the CLI writes.
  await expect(page.getByText("Exported 4 files to /proj")).toBeVisible();
  const exports = await page.evaluate(() => (window as unknown as { __exports: Record<string, unknown>[] }).__exports);
  expect(exports).toHaveLength(1);
  expect(exports[0]).toMatchObject({
    folder: "/proj",
    origin: "/repo/examples/closed_loop_ur5e/scene.json",
    robot: "ur5e",
  });
  // The cell as the studio holds it, not as a path.
  expect((exports[0]!.scenario as { steps: unknown[] }).steps).toHaveLength(48);
  expect((exports[0]!.scene as { cameras: unknown[] }).cameras).toHaveLength(2);
});

test("checks the open project and lists its problems", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Check etendue examples…" }).click();
  const dialog = page.getByRole("dialog", { name: "Check etendue examples" });
  await expect(dialog.getByTestId("project-check")).toContainText("9 cell(s), library 3 cameras, 4 lenses, 0 robot(s)");
  await expect(dialog.getByText("The project checks")).toBeVisible();
  await dialog.getByRole("button", { name: "Close" }).first().click();
  await expect(dialog).toBeHidden();
  expect(await page.evaluate(() => (window as unknown as { __checks: string[] }).__checks)).toEqual(["/repo/examples"]);

  // A project with problems: each on its own line, and the bank's notes below.
  await page.evaluate(() => {
    (window as unknown as { __projectCheck: unknown }).__projectCheck = {
      summary: {
        name: "etendue examples",
        cells: 1,
        library: {},
        robots: 0,
        notes: ["library/cameras/a.json: the bank's cameras/a has changed since it was copied"],
      },
      problems: [
        "missing: reading missing/scene.json: not found",
        "etendue-project.json: defaults.camera: no library/cameras/x.json",
      ],
    };
  });
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Check etendue examples…" }).click();
  await expect(dialog.getByText("2 problem(s)")).toBeVisible();
  await expect(dialog.getByText("defaults.camera: no library/cameras/x.json", { exact: false })).toBeVisible();
  await expect(dialog.getByText("library empty", { exact: false })).toBeVisible();
  await expect(dialog.getByText(/note: library\/cameras\/a\.json/)).toBeVisible();
});

test("a browser has neither", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await expect(page.getByRole("menuitem", { name: "Scenario (JSON)…" })).toBeVisible();
  await expect(page.getByRole("menuitem", { name: /as etendue export/ })).toHaveCount(0);
  await expect(page.getByRole("menuitem", { name: /^Check / })).toHaveCount(0);
});
