import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { launchScenarioJob, openProject } from "../helpers/sls";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("C11: a run queued behind a running job shows queued, then running with a progress bar, then succeeded", async ({ page }) => {
  const owned = await workspace("c11");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await expect(page.locator(".empty-state h1")).toHaveText("No simulations yet");
      // The worker owns a single evaluation thread, so a second scenario
      // launched while the first evaluates stays queued until the worker
      // reaches it.
      const projectId = await openProject(server.baseUrl, owned.projectDir);
      await launchScenarioJob(server.baseUrl, projectId, "move-away");
      await launchScenarioJob(server.baseUrl, projectId, "perpendicular-crossing");
      const crossing = page.locator(".sim-row", { hasText: "Perpendicular Crossing" }).first();
      await expect(crossing).toContainText("queued", { timeout: 30_000 });
      const running = page.locator(".sim-row", { hasText: "Move Away" }).first();
      await expect(running.locator(".bar")).toBeVisible({ timeout: 120_000 });
      await expect(running.locator(".sim-meta.mono")).toContainText("ticks · running");
      await crossing.locator(".row-cancel").click();
      await expect(crossing).toContainText("cancelled");
      await expect(running.getByText("succeeded").first()).toBeVisible({ timeout: 120_000 });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
