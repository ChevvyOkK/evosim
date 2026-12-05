import { defineConfig, devices } from "@playwright/test";

const baseURL = "http://127.0.0.1:34182";

export default defineConfig({
  testDir: "./tests",
  use: { ...devices["Desktop Chrome"], baseURL, trace: "retain-on-failure" },
  webServer: {
    command: "npm run preview -- --host 127.0.0.1 --port 34182 --strictPort",
    url: baseURL,
  },
});
