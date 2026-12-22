import { defineConfig } from "@playwright/test";

/**
 * End-to-end tests of the studio against a production build (`vite build` + `vite preview`).
 * WebGL runs on SwiftShader, the same on every machine; `ETENDUE_E2E_GPU=1` runs it on a Mac's GPU,
 * many times faster. The suite runs locally only: CI does not have it.
 */
export default defineConfig({
  testDir: "e2e",
  testMatch: [
    "studio.spec.ts",
    "scene_edit.spec.ts",
    "cell_edit.spec.ts",
    "library.spec.ts",
    "tauri.spec.ts",
    "tauri_tools.spec.ts",
    "renders.spec.ts",
    "drafts.spec.ts",
    "cell_builder.spec.ts",
    "optics_snr.spec.ts",
    "real.spec.ts",
    "replay.spec.ts",
    "replay_guards.spec.ts",
    "reflections.spec.ts",
    "rendered.spec.ts",
    "render_pose.spec.ts",
    "enclosure.spec.ts",
    "blur.spec.ts",
    "light.spec.ts",
    "material.spec.ts",
  ],
  globalSetup: "./e2e/global-setup.ts",
  timeout: process.env.CI ? 90_000 : 60_000,
  retries: process.env.CI ? 1 : 0,
  fullyParallel: true,
  reporter: process.env.CI ? [["list"], ["html", { open: "never" }]] : "list",
  use: {
    baseURL: "http://localhost:5179",
    viewport: { width: 1600, height: 1000 },
    launchOptions: {
      args: process.env.ETENDUE_E2E_GPU
        ? ["--use-angle=metal", "--enable-gpu"]
        : ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
    },
  },
  webServer: {
    command: "bun run build && bun x vite preview",
    url: "http://localhost:5179",
    reuseExistingServer: !process.env.CI,
    timeout: 180_000,
  },
});
