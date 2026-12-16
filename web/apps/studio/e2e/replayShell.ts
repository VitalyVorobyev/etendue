/**
 * The Real workspace's replay against the mocked shell (`./shell`), for the replay e2e specs: a
 * synthetic replay report (`fixtures/replay_report_demo_rig.json`, checked against the Rust
 * type's schema in `src/real/replay/replay.test.ts`), generated grey PNGs for its images, and kept
 * real runs to replay.
 */

import { readFileSync } from "node:fs";
import { deflateSync } from "node:zlib";

import { type Page, expect } from "@playwright/test";

import type { ReplayImage, ReplayReport } from "../src/kernel/replay";
import { installShell } from "./shell";

export const REPORT = JSON.parse(
  readFileSync(new URL("./fixtures/replay_report_demo_rig.json", import.meta.url), "utf8"),
) as ReplayReport;
export const CELL = JSON.parse(
  readFileSync(new URL("../../../../examples/cell_table.json", import.meta.url), "utf8"),
) as unknown;
export const DATASETS = "/repo/target/studio/real";
export const v = (x: number | null | undefined) => (x == null ? "null" : String(x));

/** A grey PNG of `w` × `h` with a darker square grid, as a stand-in render. */
function png(w: number, h: number): Buffer {
  const crcTable = Array.from({ length: 256 }, (_, n) => {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    return c >>> 0;
  });
  const crc = (b: Buffer) => {
    let c = 0xffffffff;
    for (const x of b) c = crcTable[(c ^ x) & 0xff]! ^ (c >>> 8);
    return (c ^ 0xffffffff) >>> 0;
  };
  const chunk = (type: string, data: Buffer) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type, "ascii"), data]);
    const sum = Buffer.alloc(4);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([len, body, sum]);
  };
  const header = Buffer.alloc(13);
  header.writeUInt32BE(w, 0);
  header.writeUInt32BE(h, 4);
  header.set([8, 0, 0, 0, 0], 8);
  const rows = Buffer.alloc((w + 1) * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) rows[y * (w + 1) + 1 + x] = (Math.floor(x / 30) + Math.floor(y / 30)) % 2 ? 200 : 60;
  }
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk("IHDR", header),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}

/** Two cameras, three views each: a 4 × 3 grid of true points, the detections near them. */
export function images(calibrated: boolean): ReplayImage[] {
  return ["cam0", "cam1"].flatMap((camera) =>
    [0, 1, 2].map((k) => {
      const truth: [number, number][] = [];
      for (let j = 0; j < 3; j++) for (let i = 0; i < 4; i++) truth.push([70 + 60 * i + k, 60 + 60 * j]);
      // The last view misses one point.
      const seen = k === 2 ? truth.slice(1) : truth;
      return {
        camera,
        capture: String(k).padStart(4, "0"),
        image: `dataset/images/${camera}/${String(k).padStart(4, "0")}.png`,
        size: [320, 240] as [number, number],
        truth,
        detected: seen.map(([x, y], i) => ({
          pixel: [x + 0.02 * ((i % 3) - 1), y + 0.015 * ((i % 2) * 2 - 1)] as [number, number],
          ...(calibrated ? { projected: [x, y] as [number, number] } : {}),
        })),
      };
    }),
  );
}

export const FAILED: ReplayReport = (() => {
  const { calibration: _, ...rest } = REPORT;
  return {
    ...rest,
    calibration_error:
      "calibrating dataset/dataset.toml: the 3 views do not determine the camera intrinsics: tilt the board about both of its axes from view to view",
  };
})();

/**
 * The mocked shell with two kept real runs: `rig` (default `demo_rig`: a rig, one replay kept,
 * twinned with `twin` when given) and `demo_cam` (one camera).
 */
export async function openReal(
  page: Page,
  { rig = "demo_rig", twin = null }: { rig?: string; twin?: object | null } = {},
): Promise<void> {
  await installShell(page);
  await page.route("**/replays/**/*.png", (route) =>
    route.fulfill({ status: 200, contentType: "image/png", body: png(320, 240) }),
  );
  await page.addInitScript(
    ([report, imgs, datasets, rigName, twinReport]) => {
      const w = window as unknown as Record<string, unknown>;
      const kept = (name: string, replays: string[], twinned = false) => ({
        name,
        folder: `${datasets}/${name}`,
        real: true,
        twin: twinned,
        split_half: false,
        replays,
      });
      const run = (topology: string) =>
        JSON.stringify({ reports: [{ real: { topology, usable_views: 3, total_views: 3 } }] });
      w.__keptReal = [kept("demo_cam", []), kept(rigName, ["table"], twinReport !== null)];
      w.__files = {
        [`${datasets}/${rigName}/real/config.json`]: JSON.stringify({ version: 2 }),
        [`${datasets}/${rigName}/real/report.json`]: run("rig_handeye"),
        [`${datasets}/${rigName}/replays/table/replay_report.json`]: JSON.stringify(report),
        ...(twinReport ? { [`${datasets}/${rigName}/twin/twin_report.json`]: JSON.stringify(twinReport) } : {}),
        [`${datasets}/demo_cam/real/config.json`]: JSON.stringify({ version: 2 }),
        [`${datasets}/demo_cam/real/report.json`]: run("single_cam_handeye"),
      };
      w.__replayImages = imgs;
      w.__replayReport = report;
    },
    [REPORT, images(true), DATASETS, rig, twin] as const,
  );
  await page.goto("/?example=closed_loop_ur5e");
  await expect(page.getByRole("treeitem", { name: /cam_left/ })).toBeVisible({ timeout: 30_000 });
  await page
    .getByRole("navigation", { name: "Workspaces" })
    .getByRole("button", { name: "Simulate", exact: true })
    .click();
  await page.getByRole("radio", { name: "Real Dataset & Replay" }).click();
  await expect(page.getByTestId("real-panel")).toBeVisible();
}

/** Show the kept real run `name`, then the Replay view (its real run named `dataset`). */
export async function replayView(page: Page, name: string, dataset = name): Promise<void> {
  await page.getByTestId("real-kept").getByRole("button", { name }).click();
  await page.getByRole("radio", { name: "Replay", exact: true }).click();
  await expect(page.getByTestId("replay-run")).toContainText(dataset);
}

export async function shot(page: Page, name: string): Promise<void> {
  const dir = process.env.ETENDUE_SHOTS;
  if (dir) await page.screenshot({ path: `${dir}/${name}.png` });
}
