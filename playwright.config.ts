import { defineConfig, devices } from "@playwright/test";

/** Runs against the static export (`npm run build` first), served on loopback. */
export default defineConfig({
  testDir: "tests/e2e",
  fullyParallel: true,
  reporter: [["list"]],
  use: {
    baseURL: "http://127.0.0.1:3210",
    trace: "retain-on-failure",
  },
  projects: [{ name: "chromium", use: { ...devices["Desktop Chrome"] } }],
  webServer: {
    command: "node scripts/serve-static.mjs out",
    url: "http://127.0.0.1:3210",
    reuseExistingServer: !process.env.CI,
  },
});
