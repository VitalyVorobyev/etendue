/** The Library workspace: the Head Designer, the Rig Designer and the component library. */

import { expect, test } from "@playwright/test";

import { loaded } from "./loaded";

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
