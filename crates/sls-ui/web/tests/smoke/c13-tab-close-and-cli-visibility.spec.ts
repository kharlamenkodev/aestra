import { type BrowserContext, expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { launchScenarioJob, openProject } from "../helpers/sls";
import { browse, openProjectThroughPicker, startScenario, workspace } from "../helpers/ui";

test("C13: closing the tab never stops a run, and an externally submitted job appears in the UI", async ({ browser }) => {
  const owned = await workspace("c13");
  let context: BrowserContext | undefined;
  try {
    context = await browser.newContext();
    const server = await startServer(owned);
    try {
      const page = await context.newPage();
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      await expect(
        page.locator(".sim-row", { hasText: "Move Away" }).first().locator(".bar"),
      ).toBeVisible({ timeout: 120_000 });
      await page.close();

      const reopened = await context.newPage();
      await browse(reopened, server.baseUrl);
      await expect(reopened.locator(".switcher-name")).toHaveText("project");
      const moved = reopened.locator(".sim-row", { hasText: "Move Away" }).first();
      await expect(moved.getByText(/running|succeeded/).first()).toBeVisible({
        timeout: 120_000,
      });
      await expect(moved.getByText("succeeded").first()).toBeVisible({ timeout: 120_000 });

      // A second scenario is launched through the public HTTP API once the
      // queue has drained; it must then appear in the UI within one polling
      // interval as a NEW row reaching succeeded.
      const projectId = await openProject(server.baseUrl, owned.projectDir);
      await launchScenarioJob(server.baseUrl, projectId, "perpendicular-crossing");
      const apiRow = reopened
        .locator(".sim-row")
        .filter({ hasText: "Perpendicular Crossing" });
      await expect(reopened.locator(".sim-row")).toHaveCount(2, { timeout: 30_000 });
      await expect(apiRow.locator(".sim-state")).toHaveText("succeeded", {
        timeout: 120_000,
      });
      await reopened.close();
    } finally {
      await server.stop();
    }
  } finally {
    try {
      await context?.close();
    } finally {
      await owned.dispose();
    }
  }
});
