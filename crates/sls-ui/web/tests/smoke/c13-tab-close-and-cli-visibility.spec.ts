import { type BrowserContext, expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { openProject, submitTinyElementJob } from "../helpers/sls";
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

      // The tiny job is submitted through the public HTTP API once the queue has
      // drained; it must then appear in the UI within one polling interval.
      const projectId = await openProject(server.baseUrl, owned.projectDir);
      await submitTinyElementJob(server.baseUrl, projectId);
      // The submitted job is the only row named exactly "Timeline" (Move Away rows
      // carry the preset label), and it must be a NEW row reaching succeeded.
      const cliRow = reopened
        .locator(".sim-row")
        .filter({ has: reopened.getByText("Timeline", { exact: true }) });
      await expect(reopened.locator(".sim-row")).toHaveCount(2, { timeout: 30_000 });
      await expect(cliRow.locator(".sim-state")).toHaveText("succeeded", {
        timeout: 30_000,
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
