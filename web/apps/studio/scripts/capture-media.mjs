/**
 * Capture sanitized public WebP stills and animated loops for README.md and the mdBook
 * from the public `examples/` scenes via `?present=1` under headless Metal Chromium.
 *
 * Usage:
 *   cd web/apps/studio && bun run build && node scripts/capture-media.mjs
 */

import { spawn } from "node:child_process";
import { mkdirSync, rmSync, statSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "@playwright/test";

const HERE = dirname(fileURLToPath(import.meta.url));
const STUDIO_DIR = resolve(HERE, "..");
const REPO_ROOT = resolve(STUDIO_DIR, "../../..");
const OUT_DIR = resolve(REPO_ROOT, "docs/media");
const WORK_DIR = resolve(REPO_ROOT, "target/media-capture");
const PORT = 5181;
const BASE_URL = `http://127.0.0.1:${PORT}`;

function runTool(cmd, args) {
  return new Promise((resolvePromise, reject) => {
    const child = spawn(cmd, args, { stdio: ["ignore", "pipe", "pipe"] });
    let stderr = "";
    child.stderr.on("data", (d) => {
      stderr += d.toString();
    });
    child.on("close", (code) => {
      if (code === 0) resolvePromise();
      else reject(new Error(`${cmd} ${args.join(" ")} exited ${code}:\n${stderr}`));
    });
  });
}

async function waitForServer(url, timeoutMs = 20_000) {
  const deadline = Date.now() + timeoutMs;
  while (Date.now() < deadline) {
    try {
      const res = await fetch(url);
      if (res.ok) return;
    } catch {
      // Server still binding.
    }
    await new Promise((r) => setTimeout(r, 150));
  }
  throw new Error(`Preview server did not respond at ${url} within ${timeoutMs}ms`);
}

function startPreview() {
  const child = spawn("bunx", ["vite", "preview", "--host", "127.0.0.1", "--port", String(PORT), "--strictPort"], {
    cwd: STUDIO_DIR,
    stdio: ["ignore", "pipe", "pipe"],
  });
  return child;
}

async function settleFrames(page, frames = 2) {
  await page.evaluate(
    (n) =>
      new Promise((res) => {
        let left = n;
        const step = () => {
          left -= 1;
          if (left <= 0) res();
          else requestAnimationFrame(step);
        };
        requestAnimationFrame(step);
      }),
    frames,
  );
}

async function openPresent(browser, example, width, height) {
  const context = await browser.newContext({
    viewport: { width, height },
    deviceScaleFactor: 1,
    colorScheme: "dark",
  });
  const page = await context.newPage();
  await page.goto(`${BASE_URL}/?present=1&example=${example}`, { waitUntil: "domcontentloaded" });
  await page.waitForSelector('[data-present-ready="1"]', { timeout: 30_000 });
  await page.waitForTimeout(300);
  await settleFrames(page, 4);
  return { context, page };
}

function lerp(a, b, t) {
  return a + (b - a) * t;
}

async function captureClip({ browser, example, name, width, height, frames, fps, orbitAt, poseAt, caption }) {
  const clipDir = resolve(WORK_DIR, name);
  mkdirSync(clipDir, { recursive: true });
  const { context, page } = await openPresent(browser, example, width, height);
  try {
    const nSamples = await page.evaluate(() => window.__etenduePresent?.sampleCount() ?? 1);
    if (caption) {
      await page.evaluate((c) => window.__etenduePresent?.setCaption(c), caption);
    }
    for (let i = 0; i < frames; i++) {
      const t = frames > 1 ? i / (frames - 1) : 0;
      const orbit = orbitAt(t);
      const poseFrac = poseAt ? poseAt(t) : t;
      const poseIdx = Math.min(nSamples - 1, Math.max(0, Math.round(poseFrac * (nSamples - 1))));
      await page.evaluate(
        ({ o, p }) => {
          window.__etenduePresent?.setOrbit(o);
          window.__etenduePresent?.setPose(p);
        },
        { o: orbit, p: poseIdx },
      );
      await settleFrames(page, 2);
      await page.waitForTimeout(20);
      await page.screenshot({ path: resolve(clipDir, `frame_${String(i).padStart(4, "0")}.png`) });
    }
    const outPath = resolve(OUT_DIR, `${name}.webp`);
    const frameDurationMs = Math.round(1000 / fps);
    const frameFiles = Array.from({ length: frames }, (_, i) =>
      resolve(clipDir, `frame_${String(i).padStart(4, "0")}.png`),
    );
    if (frames === 1) {
      await runTool("cwebp", ["-q", "88", frameFiles[0], "-o", outPath]);
    } else {
      await runTool("img2webp", [
        "-loop",
        "0",
        "-d",
        String(frameDurationMs),
        "-lossy",
        "-q",
        "78",
        "-m",
        "4",
        ...frameFiles,
        "-o",
        outPath,
      ]);
    }
    const sizeMiB = (statSync(outPath).size / (1024 * 1024)).toFixed(2);
    console.log(`wrote ${outPath} (${sizeMiB} MiB)`);
  } finally {
    await context.close();
  }
}

async function main() {
  mkdirSync(OUT_DIR, { recursive: true });
  rmSync(WORK_DIR, { recursive: true, force: true });
  mkdirSync(WORK_DIR, { recursive: true });

  const server = startPreview();
  try {
    await waitForServer(BASE_URL);
    const browser = await chromium.launch({
      headless: true,
      args: ["--use-gl=angle", "--use-angle=metal", "--enable-webgl", "--ignore-gpu-blocklist", "--no-sandbox"],
    });
    try {
      await captureClip({
        browser,
        example: "closed_loop_ur5e",
        name: "workcell-hero",
        width: 1280,
        height: 800,
        frames: 1,
        fps: 1,
        orbitAt: () => ({ azimuthDeg: 38, elevationDeg: 24, radius: 1.48, target: [0.3, 0, 0.28] }),
        poseAt: () => 0.35,
        caption: null,
      });

      await captureClip({
        browser,
        example: "closed_loop_ur5e",
        name: "workcell-orbit",
        width: 960,
        height: 600,
        frames: 48,
        fps: 12,
        orbitAt: (t) => ({
          azimuthDeg: 25 + 70 * Math.sin(t * Math.PI * 2) * 0.5,
          elevationDeg: lerp(22, 30, 0.5 - 0.5 * Math.cos(t * Math.PI * 2)),
          radius: 1.48,
          target: [0.3, 0, 0.28],
        }),
        poseAt: (t) => 0.5 - 0.5 * Math.cos(t * Math.PI * 2),
        caption: {
          eyebrow: "etendue Studio · Workcell Twin",
          title: "Textured 3D Calibration Workcell & Robot Motion",
          subtitle: "Stereo camera rig on UR5e imaging a calibration board at planned captures",
        },
      });

      await captureClip({
        browser,
        example: "rig3_laser_ur5e",
        name: "rig3-laser-cell",
        width: 960,
        height: 600,
        frames: 48,
        fps: 12,
        orbitAt: (t) => ({
          azimuthDeg: 18 + 64 * Math.sin(t * Math.PI * 2) * 0.5,
          elevationDeg: lerp(20, 32, 0.5 - 0.5 * Math.cos(t * Math.PI * 2)),
          radius: 1.38,
          target: [0.28, 0, 0.24],
        }),
        poseAt: (t) => 0.5 - 0.5 * Math.cos(t * Math.PI * 2),
        caption: {
          eyebrow: "Multi-Camera Laser Rig",
          title: "Scheimpflug Laser-Triangulation Workcell",
          subtitle: "Three-camera Scheimpflug ring & laser planes synchronized with trajectory",
        },
      });
    } finally {
      await browser.close();
    }
  } finally {
    server.kill("SIGTERM");
  }
}

await main();
