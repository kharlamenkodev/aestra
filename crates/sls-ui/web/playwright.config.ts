import { defineConfig } from "@playwright/test";

// No per-test or stage-wide time budget: each test runs to completion.
const junitOutput = process.env.SLS_UI_JUNIT ?? "../../../target/ui/junit.xml";

export default defineConfig({
  testDir: "./tests",
  workers: 2,
  expect: { timeout: 30_000 },
  reporter: [["list"], ["junit", { outputFile: junitOutput }]],
  use: { headless: true, actionTimeout: 30_000 },
  projects: [
    {
      name: "ui-smoke",
      testMatch: "smoke/*.spec.ts",
    },
    {
      name: "ui-e2e",
      testMatch: "e2e/*.spec.ts",
    },
  ],
});
