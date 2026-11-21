import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { openProject, seedFailedJobs, waitForTerminalJobs } from "../helpers/sls";
import {
  browse,
  openProjectThroughPicker,
  startScenario,
  waitForRowState,
  workspace,
} from "../helpers/ui";

test("C12: state filter chips narrow the simulation list correctly", async ({ page }) => {
  const owned = await workspace("c12");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      await waitForRowState(page, "Move Away", "succeeded");
      const projectId = await openProject(server.baseUrl, owned.projectDir);
      await seedFailedJobs(owned.projectDir, projectId, 1);
      await waitForTerminalJobs(server.baseUrl, projectId, 2);

      const chips = page.locator(".chip");
      await expect(chips.first()).toContainText("All 2");
      await chips.filter({ hasText: "Succeeded 1" }).click();
      await expect(page.locator(".sim-row")).toHaveCount(1);
      await expect(page.locator(".sim-row").first()).toContainText("Move Away");
      await chips.filter({ hasText: "Failed 1" }).click();
      await expect(page.locator(".sim-row")).toHaveCount(1);
      await expect(page.locator(".sim-row").first().locator(".sim-state")).toHaveText("failed");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
