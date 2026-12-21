/**
 * The Light workspace and the Simulate panel's Predicted rows (ADR 0014, step 1) against the
 * mocked shell (`./shell`): the server's state as the shell reports it, calib-light's pages
 * framed on their Station tab, and calib-light's score of the open cell beside the rendered
 * figures. The shell's own side (finding, starting and stopping the server, the station files,
 * the POST) is tested in Rust, against a real server in `src-tauri/src/calib_light/live_tests.rs`;
 * the score answer here is that server's answer (`src/light/fixtures`).
 */

import { type Page, expect, test } from "@playwright/test";

import answer from "../src/light/fixtures/score_ringgrid_cover.json" with { type: "json" };
import { installShell } from "./shell";

type W = Record<string, unknown>;

const RUNNING = {
  state: "running",
  exe: "/opt/calib-light/calib-light-server",
  version: "0.3.1",
  range: ">=0.3.1, <0.4",
  // Nothing listens there: the frame's address is what is checked, not its page.
  url: "http://127.0.0.1:9",
  pages: true,
};

/** A camera with physical optics and the pinhole they derive (`examples/library/cameras/imx174_lm25hc.json`). */
const PHYSICAL_CAMERA = {
  params: {
    projection: { type: "pinhole" },
    distortion: { type: "none" },
    sensor: { type: "identity" },
    intrinsics: { fx: 4503.959428331235, fy: 4503.959428331235, cx: 968, cy: 608 },
  },
  resolution: [1936, 1216],
  optics: {
    sensor: { name: "Sony IMX174", pixel_pitch_m: 5.86e-6 },
    lens: {
      name: "Kowa LM25HC",
      focal_length_m: 0.025,
      f_number: 4,
      principal_gap_m: 0,
      entrance_pupil_m: 0,
      focusing: { type: "unit" },
    },
    focus_distance_m: 0.5,
  },
};

const DOCUMENT = {
  sensor: { pixel_pitch_m: 5.86e-6, resolution: [1936, 1216], well_depth_e: 33000, read_noise_e: 3.1, peak_qe: 0.5 },
  wavelength_nm: 405,
  exposure: { type: "fixed", exposure_s: 0.02 },
};

async function openLight(page: Page): Promise<void> {
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Light", exact: true })
    .click();
  await expect(page.getByTestId("light-workspace")).toBeVisible();
}

test("says when calib-light-server is not found, and where it looked", async ({ page }) => {
  await installShell(page);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await openLight(page);
  await expect(page.getByTestId("light-state")).toHaveText("not found");
  await expect(page.getByText("calib-light-server was not found").first()).toBeVisible();
  await expect(page.getByText("Tried: /usr/local/bin/calib-light-server")).toBeVisible();
  await expect(page.getByRole("textbox", { name: "calib-light-server executable" })).toBeVisible();
  await expect(page.getByTestId("light-frame")).toHaveCount(0);
  // No project open for writing: nothing to import into.
  await expect(page.getByTestId("light-import")).toBeDisabled();
});

test("starts a server found but not running, and frames its pages on the Station tab", async ({ page }) => {
  await installShell(page);
  await page.addInitScript((running) => {
    const w = window as unknown as Record<string, unknown>;
    w.__calibLight = { state: "stopped", exe: running.exe, version: running.version, range: running.range };
    w.__calibLightStart = running;
  }, RUNNING);
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await openLight(page);
  await expect(page.getByTestId("light-state")).toHaveText("running 0.3.1");
  const frame = page.getByTestId("light-frame");
  await expect(frame).toHaveAttribute("src", "http://127.0.0.1:9/?tab=station");
  await expect(frame).toHaveAttribute("title", "calib-light");
  // The workspace is remembered, as the others are.
  await page.reload();
  await expect(page.getByTestId("light-frame")).toBeVisible({ timeout: 30_000 });
});

test("a browser has no Light workspace", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  const rail = page.getByRole("navigation", { name: "Workspaces" });
  await expect(rail.getByRole("button", { name: "Simulate", exact: true })).toBeVisible();
  await expect(rail.getByRole("button", { name: "Light", exact: true })).toHaveCount(0);
});

/** The ring-grid cell, its camera given physical optics, saved as `cover` in a project with a photometric document. */
async function openCell(page: Page): Promise<void> {
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "New project…" }).click();
  await expect(page.getByText("Opened proj")).toBeVisible();
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Save as a cell of proj…" }).click();
  await page.getByRole("textbox", { name: "Cell" }).fill("cover");
  await page.getByRole("dialog").getByRole("button", { name: "Save" }).click();
  await expect(page.getByText("Saved as cover")).toBeVisible();
  await page.evaluate(
    ([camera, doc]) => {
      const disk = JSON.parse(sessionStorage.getItem("fake-disk") ?? "{}") as Record<string, string>;
      const path = Object.keys(disk).find((p) => p.endsWith("/cover/scene.json"))!;
      const scene = JSON.parse(disk[path]!) as { cameras: Record<string, unknown>[] };
      scene.cameras[0] = { ...scene.cameras[0], ...camera };
      disk[path] = JSON.stringify(scene);
      disk["/proj/photometric_cover.json"] = JSON.stringify(doc);
      sessionStorage.setItem("fake-disk", JSON.stringify(disk));
    },
    [PHYSICAL_CAMERA, DOCUMENT] as const,
  );
  await page.goto("/");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
}

test("scores the open cell with calib-light and shows the prediction beside the rendered figures", async ({ page }) => {
  test.slow();
  await installShell(page);
  await page.addInitScript(
    ([running, score]) => {
      const w = window as unknown as Record<string, unknown>;
      w.__calibLight = running;
      w.__score = score;
    },
    [RUNNING, answer] as const,
  );
  await openCell(page);
  const predicted = page.getByTestId("predicted");
  await expect(predicted).toContainText("photometric_cover.json");
  const button = predicted.getByTestId("predicted-score");
  await expect(button).toBeEnabled();
  await button.click();
  await expect(predicted.getByTestId("predicted-found")).toContainText("96.1 %");
  await expect(predicted.getByTestId("predicted-found")).toContainText("735/765 whole");
  await expect(predicted.getByTestId("predicted-found")).toHaveAttribute("title", /calib-light's yield model/);
  await expect(predicted.getByTestId("predicted-weakest")).toContainText("capture");
  await expect(predicted.getByTestId("predicted-validated")).toContainText("outside");
  await expect(predicted.getByTestId("predicted-captures").locator("div")).toHaveCount(9);
  await expect(button).toHaveText("Score again");

  // What the studio sent: the cell as it holds it, with its document.
  const scores = await page.evaluate(() => (window as unknown as W).__scores as Record<string, unknown>[]);
  expect(scores).toHaveLength(1);
  expect(scores[0]).toMatchObject({
    origin: "/proj/cover/scene.json",
    photometric: { document: "/proj/photometric_cover.json" },
  });
  expect((scores[0]!.scene as { cameras: { optics?: unknown }[] }).cameras[0]!.optics).toBeTruthy();

  // A refusal is shown as calib-light words it.
  await page.evaluate(() => {
    (window as unknown as W).__scoreError = "calib-light refused the cell (400 Bad Request): import error: x";
  });
  await button.click();
  await expect(predicted.getByTestId("predicted-error")).toContainText("import error: x");
});

test("says what keeps a cell from being scored", async ({ page }) => {
  await installShell(page);
  await page.addInitScript((running) => {
    (window as unknown as W).__calibLight = running;
  }, RUNNING);
  // The example's camera is a bare pinhole, and there is no photometric document.
  await page.goto("/?example=ringgrid_cover_ur5e");
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  const predicted = page.getByTestId("predicted");
  await expect(predicted.getByTestId("predicted-blocked")).toContainText("physical optics");
  await expect(predicted.getByTestId("predicted-score")).toBeDisabled();
});
