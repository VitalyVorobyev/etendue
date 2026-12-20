import { existsSync, readFileSync } from "node:fs";

import { type Page, expect, test } from "@playwright/test";

import { BAKED, ROOT } from "./global-setup";

interface Baked {
  frames: string[];
  samples: { t: number; world_se3_frame: { translation: number[] }[]; capture?: { id: string } }[];
}

async function loaded(page: Page, camera = "cam_left") {
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: new RegExp(camera) })).toBeVisible({ timeout: 30_000 });
}

test("loads, bakes and shows the default example", async ({ page }) => {
  await loaded(page);
  const baked = JSON.parse(readFileSync(BAKED, "utf8")) as Baked;
  await expect(page.getByText(`0/${baked.samples.length - 1}`)).toBeVisible();
  const captures = baked.samples.filter((s) => s.capture).length;
  await expect(page.getByRole("button", { name: /capture/i })).toHaveCount(captures);
  await expect(page.getByRole("group", { name: "Scene viewport" }).locator("canvas")).toBeVisible();
});

test("a camera's world pose matches the CLI bake at a capture", async ({ page }) => {
  await loaded(page);
  const baked = JSON.parse(readFileSync(BAKED, "utf8")) as Baked;
  const k = baked.samples.flatMap((s, i) => (s.capture ? [i] : []))[3]!;
  const [x, y, z] = baked.samples[k]!.world_se3_frame[baked.frames.indexOf("cam_left")]!.translation.map((m) =>
    (m * 1000).toFixed(1),
  );

  await page
    .getByRole("button", { name: /capture/i })
    .nth(3)
    .click();
  await page.getByRole("treeitem", { name: /cam_left/ }).click();
  const world = page.getByTestId("world-pose");
  await expect(world).toContainText(`t = ${baked.samples[k]!.t.toFixed(2)} s`);
  for (const v of [x, y, z]) await expect(world).toContainText(v!);

  // The Camera Views dock shows what every camera sees.
  await page.getByRole("button", { name: "Camera Views" }).click();
  // The board is in view at every capture of this scenario.
  await expect(page.getByTestId("camera-view-cam_left")).toHaveAttribute("data-visible", "1");
  // …and rendered through the camera's remap LUT, at the camera's resolution.
  const image = page.getByRole("img", { name: "cam_left rendered image" });
  await expect(image).toHaveAttribute("width", "1280");
  await expect(image).toHaveAttribute("height", "1024");
});

test("a pose slider moves the camera live, bakes once on release, and undoes as one step", async ({ page }) => {
  const meshes: string[] = [];
  page.on("request", (r) => {
    if (r.url().endsWith(".glb")) meshes.push(r.url());
  });
  await loaded(page);
  // The robot's meshes load once, after the scene appears.
  await expect.poll(() => meshes.length, { timeout: 30_000 }).toBeGreaterThan(0);
  await page.waitForLoadState("networkidle");
  const loadedMeshes = meshes.length;
  await page.getByRole("treeitem", { name: /cam_left/ }).click();
  const world = page.getByTestId("world-pose").locator("summary");
  const before = await world.textContent();
  const bakes = () => page.evaluate(() => performance.getEntriesByName("etendue:bake").length);
  const baked = await bakes();

  const thumb = page.getByTestId("pose-x").getByRole("slider");
  const box = (await thumb.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  for (let dx = 4; dx <= 40; dx += 4) await page.mouse.move(box.x + box.width / 2 + dx, box.y + box.height / 2);
  // While dragging: the camera has moved in the world, and nothing was baked or recorded.
  await expect(world).not.toHaveText(before!);
  expect(await bakes()).toBe(baked);
  await expect(page.getByRole("button", { name: "Undo move cam_left" })).toHaveCount(0);
  await page.mouse.up();

  // On release: one bake, one undo step, no mesh fetched again.
  await expect(page.getByRole("button", { name: "Undo move cam_left" })).toBeEnabled();
  expect(await bakes()).toBe(baked + 1);
  expect(meshes.length).toBe(loadedMeshes);
  const moved = await world.textContent();
  await page.getByRole("button", { name: "Undo move cam_left" }).click();
  await expect(world).toHaveText(before!);
  await page.getByRole("button", { name: "Redo move cam_left" }).click();
  await expect(world).toHaveText(moved!);
});

test("the gizmo drags the selection live, keeps it selected, and commits one step", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /board/ }).click();
  const world = page.getByTestId("world-pose").locator("summary");
  const before = await world.textContent();
  const bakes = () => page.evaluate(() => performance.getEntriesByName("etendue:bake").length);
  const baked = await bakes();

  const host = page.locator("[data-gizmo-at]");
  await expect(host).toHaveCount(1);
  const [gx, gy] = (await host.getAttribute("data-gizmo-at"))!.split(",").map(Number);
  const box = (await page.getByRole("group", { name: "Scene viewport" }).locator("canvas").boundingBox())!;
  // The centre handle moves in the view plane.
  await page.mouse.move(box.x + gx!, box.y + gy!);
  await page.mouse.down();
  for (let d = 5; d <= 40; d += 5) await page.mouse.move(box.x + gx! + d, box.y + gy! - d / 2);
  await expect(world).not.toHaveText(before!);
  expect(await bakes()).toBe(baked);
  await page.mouse.up();

  await expect(page.getByRole("button", { name: "Undo move board" })).toBeEnabled();
  expect(await bakes()).toBe(baked + 1);
  // The release was not a click on empty space: the board is still selected.
  await expect(page.getByRole("textbox", { name: "Id" })).toHaveValue("board");
});

test("an invalid scene reports its issues and keeps the loaded one", async ({ page }) => {
  await loaded(page);
  const scene = JSON.parse(readFileSync(`${ROOT}examples/eye_in_hand_ur5e/scene.json`, "utf8")) as { version: number };
  scene.version = 2;
  await page.getByTestId("open-files").setInputFiles({
    name: "scene.json",
    mimeType: "application/json",
    buffer: Buffer.from(JSON.stringify(scene)),
  });
  const inspector = page.getByTestId("inspector");
  await expect(inspector.getByText("The scene is invalid")).toBeVisible({ timeout: 20_000 });
  await expect(inspector.getByText(/version: unsupported scene version 2/)).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible();
});

test("the eye-to-hand example loads from the picker", async ({ page }) => {
  await loaded(page);
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "eye_to_hand_ur5e" }).click();
  await expect(page.getByText("examples/eye_to_hand_ur5e")).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /board/ })).toBeVisible();
});

test("dropped files find their robots in the library", async ({ page }) => {
  await loaded(page);
  await page
    .getByTestId("open-files")
    .setInputFiles([
      `${ROOT}web/apps/studio/e2e/fixtures/perf_scene.json`,
      `${ROOT}web/apps/studio/e2e/fixtures/perf_scenario.json`,
    ]);
  await expect(page.getByRole("treeitem", { name: /cam_bl/ })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByRole("treeitem", { name: /^irb/ })).toBeVisible();
});

test("an edit rebakes in place and undoes", async ({ page }) => {
  await loaded(page);
  await page
    .getByRole("button", { name: /capture/i })
    .nth(2)
    .click();
  const position = page.getByText(/^\d+\/\d+$/);
  const before = await position.textContent();
  await page.getByRole("treeitem", { name: /cam_left/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  const width = page.getByRole("spinbutton", { name: "width" });
  await width.fill("640");
  await width.press("Enter");
  await expect(page.getByTestId("dirty")).toBeVisible();
  // The playhead stays where it was: an edit is not a new document.
  await expect(position).toHaveText(before!);
  await page.getByRole("button", { name: "Camera Views" }).click();
  await expect(page.getByRole("img", { name: "cam_left rendered image" })).toHaveAttribute("width", "640");

  await page.getByRole("button", { name: "Undo edit cam_left" }).click();
  await expect(page.getByRole("img", { name: "cam_left rendered image" })).toHaveAttribute("width", "1280");
  await expect(page.getByTestId("dirty")).toHaveCount(0);
  await expect(page.getByRole("button", { name: "Redo edit cam_left" })).toBeEnabled();
});

async function editWidth(page: Page) {
  await page.getByRole("treeitem", { name: /cam_left/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  const width = page.getByRole("spinbutton", { name: "width" });
  await width.fill("640");
  await width.press("Enter");
  await expect(page.getByTestId("dirty")).toBeVisible();
}

test("unsaved changes stay until discarded, and undo acts only where the cell shows", async ({ page }) => {
  await loaded(page);
  await editWidth(page);

  // Out of the cell's sight, Undo is absent and its shortcut does nothing.
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Head Designer" }).click();
  await expect(page.getByRole("button", { name: /^Undo/ })).toHaveCount(0);
  await page.keyboard.press("ControlOrMeta+z");
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Scene", exact: true })
    .click();
  await expect(page.getByTestId("dirty")).toBeVisible();
  await expect(page.getByRole("button", { name: "Undo edit cam_left" })).toBeEnabled();

  // Opening another cell asks first; Cancel keeps the edited one.
  const open = async () => {
    await page.getByRole("button", { name: "File" }).click();
    await page.getByRole("menuitem", { name: "eye_to_hand_ur5e" }).click();
    const ask = page.getByRole("dialog", { name: "Discard unsaved changes?" });
    await expect(ask).toContainText("eye_in_hand_ur5e");
    return ask;
  };
  await (await open()).getByRole("button", { name: "Cancel" }).click();
  await expect(page.getByRole("dialog")).toHaveCount(0);
  await expect(page.getByTestId("document-label")).toContainText("eye_in_hand_ur5e");
  await expect(page.getByTestId("dirty")).toBeVisible();

  await (await open()).getByRole("button", { name: "Discard" }).click();
  await expect(page.getByText("examples/eye_to_hand_ur5e")).toBeVisible();
  await expect(page.getByTestId("dirty")).toHaveCount(0);
});

test("closing the tab with unsaved changes gets the browser's leave-page prompt", async ({ page }) => {
  await loaded(page);
  await editWidth(page);
  const asked = new Promise<string>((resolve) =>
    page.once("dialog", (d) => {
      resolve(d.type());
      void d.dismiss();
    }),
  );
  await page.close({ runBeforeUnload: true });
  expect(await asked).toBe("beforeunload");
});

test("entities are added, refused when invalid, and removed", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^rig/ }).click();
  await page.getByRole("button", { name: "Add to the scene" }).click();
  await page.getByRole("menuitem", { name: "Camera" }).click();
  await expect(page.getByRole("treeitem", { name: /^cam\b/ })).toBeVisible();
  // It is made from the project's default camera: a physical IMX174 behind a 25 mm lens.
  await expect(page.getByTestId("inspector")).toContainText("1936×1216 px");
  // Renaming onto a taken id is refused; the field keeps the text.
  const id = page.getByRole("textbox", { name: "Id" });
  await id.fill("cam_left");
  await id.press("Enter");
  await expect(page.getByRole("treeitem", { name: /^cam\b/ })).toBeVisible();
  await id.fill("cam_top");
  await id.press("Enter");
  await expect(page.getByRole("treeitem", { name: /cam_top/ })).toBeVisible();
  await page.getByRole("button", { name: "Remove cam_top" }).click();
  await expect(page.getByRole("treeitem", { name: /cam_top/ })).toHaveCount(0);
});

test("the scene downloads in a browser", async ({ page }) => {
  await loaded(page);
  await page.getByRole("button", { name: "File" }).click();
  const downloads: string[] = [];
  page.on("download", (d) => downloads.push(d.suggestedFilename()));
  await page.getByRole("menuitem", { name: "Download scene" }).click();
  await expect.poll(() => downloads).toEqual(["scene.json", "scenario.json"]);
});

test("the Motion dock lists the program and seeks to captures", async ({ page }) => {
  await loaded(page);
  await page.getByRole("button", { name: "Motion" }).click();
  const steps = page.getByTestId("step-list");
  await expect(steps.getByRole("listitem")).toHaveCount(20);
  const baked = JSON.parse(readFileSync(BAKED, "utf8")) as Baked;
  const k = baked.samples.flatMap((s, i) => (s.capture ? [i] : []))[4]!;
  await steps.getByRole("button", { name: /cap_004/ }).click();
  await expect(page.getByText(`${k}/${baked.samples.length - 1}`)).toBeVisible();
  await expect(page.getByRole("img", { name: /Joint positions/ }).or(page.getByLabel(/Joint positions/))).toBeVisible();

  // The motion report: the program's duration, and per step the limit that sets it.
  await expect(page.getByTestId("motion-summary")).toContainText("10 captures");
  await expect(steps.getByText(/\d+\.\d\d s · \w+ (vel|acc|jer) \d+%/).first()).toBeVisible();
  await page.getByRole("radio", { name: "Velocity" }).click();
  await expect(page.getByLabel(/Joint velocities/)).toBeVisible();

  // Pinning the IK solutions is one undoable edit.
  await page.getByRole("button", { name: "Resolve IK", exact: true }).click();
  await expect(steps.getByLabel("IK pinned").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Resolve IK", exact: true })).toBeDisabled();
  await expect(page.getByRole("button", { name: "Undo resolve IK" })).toBeEnabled();

  // The capture poses download as CSV.
  const download = page.waitForEvent("download");
  await page.getByRole("button", { name: "File" }).click();
  await page.getByRole("menuitem", { name: "Captures of ur5e (CSV)…" }).click();
  const csv = await (await download).path().then((p) => readFileSync(p, "utf8"));
  const lines = csv.trim().split("\n");
  expect(lines[0]).toMatch(/^capture,t,x,y,z,qx,qy,qz,qw,rx,ry,rz,shoulder_pan_joint/);
  expect(lines).toHaveLength(11);
});

test("a library robot is added and removed as one edit", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^world/ }).click();
  await page.getByRole("button", { name: "Add to the scene" }).click();
  // Only redistributable robots are built into the studio.
  await expect(page.getByRole("menuitem", { name: /local only/ })).toHaveCount(0);
  await page.getByRole("menuitem", { name: "igus ReBeL 6DOF" }).click();
  await expect(page.getByRole("treeitem", { name: /^igus_rebel_6dof/ })).toBeVisible({ timeout: 30_000 });
  await expect(page.getByTestId("inspector")).toContainText("igus ReBeL 6DOF");
  await page.getByRole("button", { name: "Undo add igus_rebel_6dof" }).click();
  await expect(page.getByRole("treeitem", { name: /^igus_rebel_6dof/ })).toHaveCount(0);
  await page.getByRole("button", { name: "Redo add igus_rebel_6dof" }).click();
  await page.getByRole("treeitem", { name: /^igus_rebel_6dof/ }).click();
  await page.getByRole("button", { name: "Remove igus_rebel_6dof" }).click();
  await expect(page.getByRole("treeitem", { name: /^igus_rebel_6dof/ })).toHaveCount(0);
});

test("the robot library compares robots, adds one and replaces it", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^world/ }).click();
  await page.getByRole("button", { name: "Add to the scene" }).click();
  await page.getByRole("menuitem", { name: "Robot library…" }).click();
  const library = page.getByTestId("robot-library");
  await expect(library).toBeVisible();
  // Each robot's joints, limits and reach (the kernel's FK over joint vectors through the limits).
  await library.getByRole("button", { name: /ABB IRB 1200/ }).click();
  const facts = page.getByTestId("robot-facts");
  await expect(facts).toContainText("6 axes");
  await expect(facts).toContainText(/TCP up to \d+ mm from the base/);
  await page.getByRole("button", { name: "Add to world" }).click();
  await expect(page.getByRole("treeitem", { name: /^abb_irb1200_5_90/ })).toBeVisible({ timeout: 30_000 });

  // With the new robot selected, another replaces it in place: one undoable edit.
  await page.getByRole("treeitem", { name: /^abb_irb1200_5_90/ }).click();
  await page.getByRole("button", { name: "Add to the scene" }).click();
  await page.getByRole("menuitem", { name: "Robot library…" }).click();
  await library.getByRole("button", { name: "igus ReBeL 6DOF" }).click();
  await expect(facts).toContainText("6 axes");
  await page.getByRole("button", { name: "Replace abb_irb1200_5_90" }).click();
  await expect(page.getByTestId("inspector")).toContainText("igus ReBeL 6DOF", { timeout: 30_000 });
  await expect(page.getByRole("button", { name: "Undo replace abb_irb1200_5_90" })).toBeEnabled();
});

test("the rig builder lays out a six-camera ring with a laser per camera", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^rig/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  await page.getByRole("button", { name: "Lay out cameras" }).click();
  // The rig's two cameras become a layout of two.
  await expect(page.getByRole("treeitem", { name: /rig_cam1/ })).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toHaveCount(0);
  await page.getByRole("radio", { name: "6" }).click();
  await expect(page.getByRole("treeitem", { name: /rig_cam5/ })).toBeVisible();
  await page.getByRole("switch", { name: /One laser per camera/ }).click();
  await expect(page.getByRole("treeitem", { name: /rig_laser5/ })).toBeVisible();
  await page.getByRole("button", { name: "Camera Views" }).click();
  await expect(page.getByTestId("camera-grid").getByRole("region")).toHaveCount(6);
  // Each change is its own undo step.
  await page.getByRole("button", { name: "Undo set rig lasers" }).click();
  await expect(page.getByRole("treeitem", { name: /rig_laser5/ })).toHaveCount(0);
  await expect(page.getByTestId("camera-grid").getByRole("region")).toHaveCount(6);
  await expect(page.getByRole("button", { name: "Undo set rig count, radius m" })).toBeEnabled();
});

test("Simulate gives six cameras large images beside the 3D view and one controls panel", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await loaded(page);
  await page.getByRole("treeitem", { name: /^rig/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  await page.getByRole("button", { name: "Lay out cameras" }).click();
  await page.getByRole("radio", { name: "6" }).click();
  await expect(page.getByRole("treeitem", { name: /rig_cam5/ })).toBeVisible();
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  // Three areas: the 3-D view and the wall, and the one panel; no settings column on the left.
  await expect(page.getByRole("complementary")).toHaveCount(1);
  await expect(page.getByRole("complementary", { name: "Controls" }).getByTestId("simulate-panel")).toBeVisible();
  const wall = page.getByTestId("observations");
  await expect(wall.getByTestId("camera-grid").getByRole("region")).toHaveCount(6);
  const image = wall.getByRole("img", { name: "rig_cam0 rendered image" });
  await expect(image).toBeVisible();
  await expect.poll(async () => (await image.boundingBox())?.width ?? 0).toBeGreaterThanOrEqual(240);
});

test("a target becomes a PuzzlePole, drawn and seen as a cylinder", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^board/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  await page.getByRole("combobox", { name: "Target kind" }).click();
  await page.getByRole("option", { name: "PuzzleBoard" }).click();
  await expect(page.getByRole("spinbutton", { name: "origin row" })).toBeVisible();
  await page.getByRole("combobox", { name: "Target kind" }).click();
  await page.getByRole("option", { name: /PuzzlePole/ }).click();
  await expect(page.getByTestId("inspector")).toContainText("⌀");
  await page.getByRole("combobox", { name: "Squares around" }).click();
  await page
    .getByRole("option", { name: /^18 squares/ })
    .first()
    .click();
  await expect(page.getByTestId("inspector")).toContainText("⌀ 143.2 mm");
  await page.getByRole("button", { name: "Undo set board circumference squares, start row" }).click();
  await expect(page.getByTestId("inspector")).toContainText("⌀ 95.5 mm");
});

test("a target gets surface optics and a cover, and a light table joins the scene", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^board/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  await page.getByRole("switch", { name: /Surface optics/ }).click();
  await expect(page.getByRole("spinbutton", { name: /White reflectance/ })).toBeVisible();
  await page.getByRole("switch", { name: /Cover/ }).click();
  await expect(page.getByRole("spinbutton", { name: "Cover thickness" })).toBeVisible();
  await page.getByRole("combobox", { name: "Cover finish" }).click();
  await page.getByRole("option", { name: "Anti-glare" }).click();
  await expect(page.getByRole("spinbutton", { name: /Anti-glare lobe/ })).toBeVisible();
  await page.getByRole("button", { name: "Undo set board cover finish" }).click();
  await expect(page.getByRole("spinbutton", { name: /Anti-glare lobe/ })).toHaveCount(0);

  await page.getByRole("button", { name: "Add to the scene" }).click();
  await page.getByRole("menuitem", { name: /Flat light table/ }).click();
  await expect(page.getByRole("treeitem", { name: /^light_table/ })).toBeVisible();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  const inspector = page.getByTestId("inspector");
  await expect(inspector).toContainText("annulus 125–350 mm");
  await expect(page.getByRole("slider", { name: "outer" })).toBeVisible();
});

test("the sphere generator previews candidates and applies the kept ones", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Motion" }).click();
  await page.getByRole("radio", { name: "Generate poses" }).click();
  const summary = page.getByTestId("generator-summary");
  await expect(summary).toContainText("48 candidates");
  const apply = page.getByRole("button", { name: /^Apply \d+ poses$/ });
  await expect(apply).toBeEnabled();
  const kept = Number((await apply.textContent())!.match(/\d+/)![0]);
  expect(kept).toBeGreaterThan(10);
  // The example's own spec (2 radii × 2 θ × 6 φ × 2 rolls); fewer azimuths, fewer candidates.
  const phiSteps = page.getByRole("spinbutton", { name: "φ steps" });
  await phiSteps.fill("4");
  await phiSteps.press("Enter");
  await expect(summary).toContainText("32 candidates");
  const applied = Number((await apply.textContent())!.match(/\d+/)![0]);
  await apply.click();
  // The program is the kept poses: a pinned PTP and a capture each.
  await expect(page.getByTestId("step-list").getByRole("listitem")).toHaveCount(2 * applied);
  await expect(page.getByTestId("step-list").getByLabel("IK pinned").first()).toBeVisible();
  await expect(page.getByRole("button", { name: "Undo generate poses" })).toBeEnabled();
});

test("Suggest poses picks a budget by the predicted system σ, below the grid's", async ({ page }) => {
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Motion" }).click();
  await page.getByRole("radio", { name: "Generate poses" }).click();
  const suggest = page.getByTestId("suggest-poses");
  await expect(suggest.getByRole("figure")).toBeVisible();
  const budget = page.getByRole("spinbutton", { name: "Pose budget" });
  await budget.fill("8");
  await budget.press("Enter");
  // G18.1's cell and budget: 0.0362 mm suggested against the grid's 0.0462 mm.
  await expect(suggest).toContainText("0.0362 mm");
  await expect(suggest).toContainText("0.0462 mm");
  await suggest.getByRole("button", { name: "Apply 8 suggested poses" }).click();
  await expect(page.getByTestId("step-list").getByRole("listitem")).toHaveCount(2 * 8);
  await expect(page.getByRole("button", { name: "Undo generate poses" })).toBeEnabled();
});

test("the Camera Views dock marks the corners the arm hides (P22a)", async ({ page }) => {
  // The robot meshes are git-ignored (tools/robot-assets/build.py); CI does not build them.
  test.skip(!existsSync(`${ROOT}/assets/robots/ur5e/meshes/wrist_3_link.glb`), "robot meshes not built");
  await loaded(page);
  await page.getByRole("button", { name: "Camera Views" }).click();
  const view = page.getByTestId("camera-view-cam_left");
  // cap_001: the whole board in view; cap_004: the arm hides most of it (`etendue gt`: 40 of 43).
  await page
    .getByRole("button", { name: /capture/i })
    .nth(1)
    .click();
  await expect(view).toHaveAttribute("data-blocked", "0");
  await page
    .getByRole("button", { name: /capture/i })
    .nth(4)
    .click();
  await expect(view).toHaveAttribute("data-blocked", /^[1-9]\d+$/, { timeout: 15_000 });
});

test("each camera of a laser ring shows its own laser's stripe", async ({ page }) => {
  await page.goto("/?example=rig3_laser_ur5e");
  await expect(page.getByRole("treeitem", { name: /rig_cam0/ })).toBeVisible({ timeout: 30_000 });
  await page.getByRole("button", { name: "Camera Views" }).click();
  for (const camera of ["rig_cam0", "rig_cam1", "rig_cam2"]) {
    // One stripe: its own laser's, not the other two.
    await expect(page.getByTestId(`camera-view-${camera}`)).toHaveAttribute("data-stripes", "1");
  }
});

test("Simulate shows the 3D view beside a wall of every camera, and the laser hexagon", async ({ page }) => {
  await page.goto("/?example=rig3_laser_ur5e");
  await expect(page.getByRole("treeitem", { name: /rig_cam0/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  const split = page.getByTestId("simulate-split");
  await expect(split).toHaveAttribute("data-orientation", "horizontal");
  // Three cameras, live, each with its image size.
  const wall = page.getByTestId("observations");
  await expect(wall.getByTestId("camera-grid").getByRole("region")).toHaveCount(3);
  await expect(wall.getByRole("img", { name: "rig_cam0 rendered image" })).toHaveAttribute("width", "1280");
  await expect(wall.getByTestId("image-size-rig_cam0")).toBeVisible();
  // A symmetric ring of three lasers: three lines on the board, at one distance from the axis.
  const hexagon = page.getByTestId("laser-hexagon");
  await expect(hexagon).toHaveAttribute("data-lines", "3");
  await expect(hexagon).toHaveAttribute("data-closed", "true");
  // The kernel's numbers (etendue-core::assembly, as G27.1 measures them).
  await expect(hexagon.getByTestId("laser-hexagon-metrics")).toContainText("inradius");
  await expect(hexagon.getByTestId("laser-hexagon-metrics")).toContainText("side spread 0.0 %");
  // The lasers fire one at a time: the others' stripes are only a diagnostic, off (in the controls panel).
  const panel = page.getByTestId("simulate-panel");
  // (The chip says "Other lasers"; that no camera captures them is its tooltip, so the chips keep to one line.)
  const others = panel.getByRole("switch", { name: "Other lasers" });
  await expect(others).toBeVisible();
  await expect(others).toHaveAttribute("title", /^Not captured: .*no camera captures/);
  await expect(others).toHaveAttribute("aria-checked", "false");
  // A click on a camera's name shows it alone, another shows them all.
  await wall.getByRole("button", { name: "rig_cam1" }).first().click();
  await expect(wall.getByTestId("camera-grid").getByRole("region")).toHaveCount(1);
  await wall.getByRole("button", { name: "rig_cam1" }).first().click();
  await expect(wall.getByTestId("camera-grid").getByRole("region")).toHaveCount(3);
  // Stacked; the controls panel folds away and opens again; the wall alone, then the 3-D view back.
  await page.getByRole("button", { name: "Place the cameras under the 3D view" }).click();
  await expect(split).toHaveAttribute("data-orientation", "vertical");
  await page.getByRole("button", { name: "Hide the controls panel" }).click();
  await expect(panel).toHaveCount(0);
  await page.getByRole("button", { name: "Show the controls panel" }).click();
  await expect(panel).toBeVisible();
  await page.getByRole("button", { name: "Place the cameras beside the 3D view" }).click();
  await page.getByRole("button", { name: "Hide the 3D view" }).click();
  await expect(split.getByTestId("viewport")).toHaveCount(0);
  await expect(wall.getByTestId("camera-grid").getByRole("region")).toHaveCount(3);
  await page.getByRole("button", { name: "Show the 3D view" }).click();
  await expect(split.getByTestId("viewport")).toBeVisible();
  // One view style, its controls icons in one bar: a cell without lights says so.
  const bar = page.getByRole("toolbar", { name: "View" });
  await expect(bar.getByRole("button", { name: "Frustums" })).toHaveAttribute("aria-pressed", "true");
  await expect(bar.getByRole("button", { name: "Auto exposure" })).toHaveAttribute("aria-pressed", "true");
  await expect(bar.getByRole("button", { name: "Laser hexagon" })).toHaveAttribute("aria-pressed", "true");
  await expect(page.getByRole("radio", { name: "Physical" })).toHaveCount(0);
  await expect(bar.getByTestId("no-lights")).toBeVisible();
  // The laser hexagon folds into the bar and comes back from it.
  await bar.getByRole("button", { name: "Laser hexagon" }).click();
  await expect(page.getByTestId("laser-hexagon")).toHaveCount(0);
  await bar.getByRole("button", { name: "Laser hexagon" }).click();
  await expect(page.getByTestId("laser-hexagon")).toBeVisible();
});

test("the Head Designer inside Library designs a laser head: Scheimpflug, handles, optimiser", async ({ page }) => {
  await loaded(page);
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Head Designer" }).click();
  const section = page.getByTestId("section-view");
  await expect(section).toBeVisible();
  const figures = page.getByTestId("optics-readouts");
  await expect(figures).toContainText("100 % seen");
  // The laser line on the sensor at seven ranges, and its width (the StingRay's waist is known).
  await expect(page.getByTestId("sensor-stripes").locator("[data-range-mm]")).toHaveCount(7);
  // The head in 3-D, and back to its section.
  await page.getByRole("radio", { name: "3-D" }).click();
  await expect(page.getByTestId("anatomy-3d").locator("canvas")).toBeVisible();
  await page.getByRole("radio", { name: "Section" }).click();
  await expect(section).toBeVisible();

  // Against range, as charts: the blur and the stripe's width, and the resolution.
  const views = page.getByTestId("range-views");
  await views.getByRole("radio", { name: "Blur" }).click();
  await expect(views.getByRole("img", { name: "Blur and stripe width against range" })).toBeVisible();
  await expect(views).toContainText("stripe, worst");
  await views.getByRole("radio", { name: "Resolution" }).click();
  await expect(views.getByRole("img", { name: "Resolution against range" })).toBeVisible();
  await views.getByRole("radio", { name: "Sensor" }).click();
  await expect(figures).toContainText(/stripe width\s*[\d.]+ – [\d.]+ px/);
  await page.getByTestId("plane-map").getByRole("radio", { name: "Stripe" }).click();
  await expect(page.getByRole("img", { name: "Stripe over the window" })).toBeVisible();
  // The StingRay is focusable, so it is focused at the aim point; focused at the laser itself, its
  // thinnest stripe is many times wider (the widest is the camera's own blur, at the window's ends).
  await page.locator("summary", { hasText: /^Laser/ }).click();
  await expect(page.getByTestId("laser-waist")).toBeVisible();
  const thinnest = async () =>
    Number(/stripe width\s*([\d.]+) – [\d.]+ px/.exec((await figures.textContent()) ?? "")?.[1] ?? NaN);
  const focused = await thinnest();
  const laserFocus = page.getByTestId("laser-focus").getByRole("spinbutton");
  await laserFocus.fill("0");
  await laserFocus.press("Enter");
  await expect.poll(thinnest).toBeGreaterThan(3 * focused);
  await page.getByRole("button", { name: "Focus at the aim" }).click();
  await expect.poll(thinnest).toBeCloseTo(focused, 1);

  // The Scheimpflug setting puts the laser plane in focus: the window is left with diffraction.
  await page.getByRole("button", { name: "Scheimpflug" }).click();
  await expect(figures).toContainText("laser plane in focus");

  // Dragging the focus handle along the axis refocuses.
  const focus = page.getByTestId("focus").getByRole("spinbutton");
  const before = await focus.inputValue();
  const handle = section.locator('[data-handle="focus"]');
  const box = (await handle.boundingBox())!;
  await page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await page.mouse.down();
  await page.mouse.move(box.x + box.width / 2 + 60, box.y + box.height / 2, { steps: 5 });
  await page.mouse.up();
  await expect(focus).not.toHaveValue(before);
  await expect(figures).not.toContainText("laser plane in focus");

  // With the sensor kept square, the optimiser trades defocus against diffraction.
  await page.locator("summary", { hasText: /^Optimise/ }).click();
  await page.getByText("Tilt the sensor").click();
  await page.getByRole("button", { name: "Optimise" }).click();
  const optimum = page.getByTestId("optimum");
  await expect(optimum).toContainText("0.00°, 0.00°");
  await optimum.getByRole("button", { name: "Apply" }).click();
  await expect(page.getByRole("spinbutton", { name: "tilt x value" })).toHaveValue(/^-?0[.,]00$/);

  // The lens search: every library lens optimised on the head the same way, ranked; one applied.
  await page.getByRole("button", { name: /^Search \d+ lenses$/ }).click();
  const search = page.getByTestId("lens-search");
  await expect(search.getByRole("button", { name: "Apply" })).toHaveCount(3);
  await search.getByRole("button", { name: "Apply" }).first().click();
  await expect(search).toHaveCount(0);

  // Placed in the cell: a physical camera with the laser on its body, one undoable edit.
  await page.getByRole("button", { name: "Place in cell" }).click();
  await expect(
    page.getByRole("navigation", { name: "Workspaces" }).getByRole("button", { name: "Scene", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("treeitem", { name: /head_cam/ })).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /head_laser/ })).toBeVisible();
  await expect(page.getByRole("textbox", { name: "Id" })).toHaveValue("head_cam");
  await expect(page.getByRole("button", { name: "Undo place Laser head" })).toBeEnabled();
});

test("the Rig Designer inside Library lays out a stereo pair and a ring of heads, and places them", async ({
  page,
}) => {
  await loaded(page);
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Rig Designer" }).click();
  await expect(page.getByTestId("rig-view")).toBeVisible();
  const figures = page.getByTestId("rig-readouts");
  await expect(figures).toContainText("2 cameras");
  const seen2 = page.getByTestId("rig-seen-2");
  await expect(seen2).not.toHaveText(/^0[.,]00 cm³$/);

  // A wider baseline, typed: the pair's geometry follows.
  const baseline = page.getByTestId("baseline").getByRole("spinbutton");
  await baseline.fill("200");
  await baseline.press("Enter");
  await expect(figures).toContainText("200 mm");

  // The side slice draws each camera's sharp range along its axis; its ρ handle widens the pair.
  const side = page.getByTestId("rig-slice-side");
  await expect(side.locator("[data-sharp]")).toHaveCount(2);
  const knob = (await side.locator('[data-handle="radius"]').boundingBox())!;
  await page.mouse.move(knob.x + knob.width / 2, knob.y + knob.height / 2);
  await page.mouse.down();
  for (let dx = 5; dx <= 40; dx += 5) await page.mouse.move(knob.x + knob.width / 2 + dx, knob.y + knob.height / 2);
  await page.mouse.up();
  await expect(page.getByTestId("baseline").getByRole("spinbutton")).not.toHaveValue(/^200/);

  // A ring of the Optics workspace's head: every camera has its laser, and the rig measures.
  await page.getByRole("combobox", { name: "unit" }).click();
  await page.getByRole("option", { name: /\(Optics\)/ }).click();
  await page.getByRole("radio", { name: "Ring" }).click();
  await expect(figures).toContainText("3 cameras · 3 lasers");
  await expect(page.getByTestId("rig-measured")).not.toHaveText(/^0[.,]00 cm³$/);

  // Placed in the cell: a rig frame with its expanded cameras and lasers, one undoable edit.
  await page.getByRole("button", { name: "Place in cell" }).click();
  await expect(
    page.getByRole("navigation", { name: "Workspaces" }).getByRole("button", { name: "Scene", exact: true }),
  ).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("treeitem", { name: /stereo_pair_cam2/ })).toBeVisible();
  await expect(page.getByRole("treeitem", { name: /stereo_pair_laser2/ })).toBeVisible();
  await expect(page.getByRole("button", { name: "Undo place Stereo pair" })).toBeEnabled();
});

test("the Motion dock jogs a robot and teaches its pose", async ({ page }) => {
  await loaded(page);
  await page.getByRole("button", { name: "Motion" }).click();
  const steps = page.getByTestId("step-list").locator(":scope > li");
  const before = await steps.count();
  await page.getByRole("radio", { name: "Jog" }).click();
  const tcp = page.getByTestId("jog-tcp");
  const start = await tcp.textContent();

  // A joint, typed: FK moves the TCP, without a bake.
  const j1 = page.getByTestId("joint-0").getByRole("spinbutton");
  await j1.fill("40");
  await j1.press("Enter");
  await expect(tcp).not.toHaveText(start!);
  const afterJoint = await tcp.textContent();

  // A Cartesian step along the tool's z: IK keeps the arm continuous.
  await page.getByRole("button", { name: "Jog +z" }).click();
  await expect(tcp).not.toHaveText(afterJoint!);
  await expect(page.getByText("Out of reach")).toHaveCount(0);

  // Taught: a PTP move to the pose and a capture, one undoable edit; the program grows by two.
  await page.getByRole("button", { name: "Add PTP + capture" }).click();
  await expect(page.getByRole("button", { name: "Undo teach a capture" })).toBeEnabled();
  await page.getByRole("radio", { name: "Program" }).click();
  await expect(steps).toHaveCount(before + 2);

  // And deleted again from the program.
  await steps.last().hover();
  await page.getByRole("button", { name: `Delete step ${before + 2}` }).click();
  await expect(steps).toHaveCount(before + 1);

  // A step re-taught in place: the program keeps its length, the step its place.
  await page.getByRole("radio", { name: "Jog" }).click();
  await page.getByRole("button", { name: "Jog +x" }).click();
  const reteach = page.getByTestId("reteach");
  await reteach.getByRole("combobox", { name: "Step to re-teach" }).click();
  await page.getByRole("option", { name: "Step 1: PTP" }).click();
  await reteach.getByRole("button", { name: "Re-teach here" }).click();
  await expect(page.getByRole("button", { name: "Undo re-teach step 1" })).toBeEnabled();
  await page.getByRole("radio", { name: "Program" }).click();
  await expect(steps).toHaveCount(before + 1);
  await expect(steps.first()).toContainText("PTP");
});

test("the Library workspace in a browser: built-ins read-only, a bank to choose, filters", async ({ page }) => {
  await loaded(page);
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await expect(page.getByTestId("library-layers")).toContainText("Choose a bank folder first");
  const list = page.getByTestId("library-list");
  await expect(list.locator('[data-layer="project"]')).toHaveCount(0);

  // Filtering by kind and text.
  await page.getByRole("combobox", { name: "Kind" }).click();
  await page.getByRole("option", { name: "Targets" }).click();
  await expect(list.getByTestId("library-row")).toHaveCount(4);
  await page.getByRole("searchbox", { name: "Filter the library" }).fill("25 mm squares");
  await expect(list.getByTestId("library-row")).toHaveCount(1);

  // A built-in target: its JSON is shown read-only, and nothing writes into the examples.
  await list.getByTestId("library-row").click();
  const detail = page.getByTestId("library-detail");
  await expect(detail.getByText("Built-in items are read-only")).toBeVisible();
  await expect(detail.getByRole("button", { name: "Use in project" })).toBeDisabled();
  await expect(detail.getByRole("button", { name: "Duplicate…" })).toBeDisabled();
  await detail.getByText("Raw JSON").click();
  await expect(detail.getByRole("textbox", { name: "JSON" })).toHaveValue(/"square_size_m": 0.025/);
});

test("the Projects workspace lists the open project's cells and opens one", async ({ page }) => {
  await loaded(page);
  const rail = page.getByRole("navigation", { name: "Workspaces" });
  await rail.getByRole("button", { name: "Projects", exact: true }).click();
  const projects = page.getByTestId("projects-workspace");
  await expect(projects.getByTestId("open-project")).toContainText("etendue examples");
  await expect(projects.getByRole("button", { name: /^eye_in_hand_ur5e/ })).toHaveAttribute("aria-current", "true");
  // A browser lists no folders of the computer.
  await expect(projects).toContainText("In a browser, open a project folder");

  await projects.getByRole("button", { name: /^laser_ur5e/ }).click();
  await expect(rail.getByRole("button", { name: "Scene", exact: true })).toHaveAttribute("aria-current", "page");
  await expect(page.getByRole("treeitem", { name: /^laser/ })).toBeVisible({ timeout: 30_000 });
  const status = page.getByRole("group", { name: "Status" });
  await expect(status).toContainText("etendue examples");
  await expect(status).toContainText("2 cameras, 1 lasers");
});

test("a target becomes a ring grid on a reader, sized to its display", async ({ page }) => {
  await loaded(page);
  await page.getByRole("treeitem", { name: /^board/ }).click();
  await page.getByTestId("hardware-specs").locator("summary").first().click();
  const inspector = page.getByTestId("inspector");
  await page.getByRole("combobox", { name: "Target device housing" }).click();
  await page.getByRole("option", { name: /InkPad 4/ }).click();
  await expect(inspector).toContainText("118.9 mm × 158.5 mm (1404 × 1872, 300 DPI)");
  await expect(page.getByRole("group", { name: "Status" })).toContainText("chessboard on InkPad 4");

  await page.getByRole("combobox", { name: "Target kind" }).click();
  await page.getByRole("option", { name: "Coded RingGrid" }).click();
  await expect(inspector).toContainText("Fits the display");
  await expect(inspector).toContainText("codebook ≤ 893");
  // A pitch too coarse for the grid's rows and columns no longer fits.
  await page.getByRole("spinbutton", { name: "pitch", exact: true }).fill("12");
  await page.getByRole("spinbutton", { name: "pitch", exact: true }).press("Enter");
  await expect(inspector).toContainText("Larger than the display");
  await page.getByRole("button", { name: "Fine (4.0 mm)" }).click();
  await expect(inspector).toContainText("Fits the display");
});
