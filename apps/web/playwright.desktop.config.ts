// The native handoff test needs Cargo. The regular browser suite runs without it.
import { defineConfig } from "@playwright/test";

import base from "./playwright.config";

export default defineConfig({
  ...base,
  timeout: 120_000,
  use: { ...base.use, trace: "off" },
  projects: [
    { name: "desktop", testMatch: "**/desktop-auth.run.ts", use: { browserName: "chromium" } },
  ],
});
