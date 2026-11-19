import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { admitTimelineJob, openProject, streamPresetTicks } from "../helpers/sls";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("C11: the first run in an empty project goes queued, running with a progress bar, then succeeded", async ({ page }) => {
  const owned = await workspace("c11");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await expect(page.locator(".empty-state h1")).toHaveText("No simulations yet");
      // The preset alone starts too fast for the one-second poll to render the
      // queued state, so the honest queued state is seeded through the public API.
      const projectId = await openProject(server.baseUrl, owned.projectDir);
      const jobId = await admitTimelineJob(server.baseUrl, projectId, "move-away");
      const row = page.locator(".sim-row", { hasText: "Timeline" }).first();
      await expect(row.locator(".sim-state")).toHaveText("queued", { timeout: 30_000 });
      await streamPresetTicks(server.baseUrl, projectId, jobId, "move-away");
      await expect(row.locator(".bar")).toBeVisible({ timeout: 120_000 });
      await expect(row.locator(".sim-meta.mono")).toContainText("ticks · running");
      await expect(row.getByText("succeeded").first()).toBeVisible({ timeout: 120_000 });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
