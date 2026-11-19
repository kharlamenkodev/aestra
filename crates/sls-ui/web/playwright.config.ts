import { defineConfig } from "@playwright/test";

// The two suites run as separate stages; each stage sets its own JUnit path and
// stage-wide wall-clock budget (the per-test budgets live on the projects).
const junitOutput = process.env.SLS_UI_JUNIT ?? "../../../target/ui/junit.xml";
const stageBudget = Number(process.env.SLS_UI_STAGE_BUDGET ?? 0);

export default defineConfig({
  testDir: "./tests",
  workers: 2,
  expect: { timeout: 30_000 },
  globalTimeout: stageBudget > 0 ? stageBudget : undefined,
  reporter: [["list"], ["junit", { outputFile: junitOutput }]],
  use: { headless: true, actionTimeout: 30_000 },
  projects: [
    {
      name: "ui-smoke",
      testMatch: "smoke/*.spec.ts",
      timeout: 300_000, // the smoke stage's 5-minute budget
    },
    {
      name: "ui-e2e",
      testMatch: "e2e/*.spec.ts",
      timeout: 900_000, // the deep stage's 15-minute budget
    },
  ],
});
