/**
 * P22b in the studio: the Optics workspace's stripe radiometry. The examples' head (IMX174 with
 * its QE curve, the 30 mW StingRay) is mapped by SNR over its window; the exposure the target SNR
 * asks for brings the dimmest point to it, and enough power saturates the stripe.
 */

import { type Page, expect, test } from "@playwright/test";

async function optics(page: Page) {
  await page.goto("/?example=eye_in_hand_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Library", exact: true })
    .click();
  await page.getByRole("radio", { name: "Head Designer" }).click();
  await expect(page.getByTestId("section-view")).toBeVisible();
  await page.locator("summary", { hasText: /^Exposure/ }).click();
}

/** A number field of the form: typed in and kept. */
async function set(page: Page, testId: string, value: string) {
  const field = page.getByTestId(testId).getByRole("spinbutton");
  await field.fill(value);
  await field.press("Enter");
}

test("the Optics workspace maps the stripe's SNR and recommends an exposure for a target", async ({ page }) => {
  await optics(page);
  const map = page.getByTestId("plane-map");
  await map.getByRole("radio", { name: "SNR" }).click();
  await expect(page.getByRole("img", { name: "SNR over the window" })).toBeVisible();
  await expect(map).toContainText("black: SNR 20");
  await map.getByRole("radio", { name: "Signal" }).click();
  await expect(page.getByRole("img", { name: "Signal over the window" })).toBeVisible();

  const stripe = page.getByTestId("stripe-readouts");
  const dimmest = async () => Number(/dimmest.*?SNR ([\d.]+)/s.exec((await stripe.textContent()) ?? "")?.[1] ?? NaN);
  await expect(stripe).toContainText("saturates at");
  // Too short an exposure leaves the dimmest point under the target; the recommendation meets it.
  await set(page, "exposure", "5");
  await expect.poll(dimmest).toBeLessThan(20);
  await page.getByRole("button", { name: "Exposure for SNR" }).click();
  await expect.poll(dimmest).toBeCloseTo(20, 1);
  // A higher target asks for more power at this exposure.
  await set(page, "target-snr", "40");
  await page.getByRole("button", { name: "Power for SNR" }).click();
  await expect.poll(dimmest).toBeCloseTo(40, 1);

  // Enough power fills the well: the readouts and the map say so.
  await set(page, "laser-power", "20000");
  await expect(stripe.getByText(/^(?!0\.0 %)[\d.]+ %$/)).toBeVisible();
  await map.getByRole("radio", { name: "SNR" }).click();
  await expect(map).toContainText("magenta: saturated");
});
