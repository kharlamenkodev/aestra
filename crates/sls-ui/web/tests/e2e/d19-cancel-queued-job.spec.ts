import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import {
  browse,
  openProjectThroughPicker,
  startScenario,
  waitForRowState,
  workspace,
} from "../helpers/ui";

test("D19: cancelling a queued job prevents its execution while the running job completes", async ({ page }) => {
  const owned = await workspace("d19");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Perpendicular Crossing");
      await startScenario(page, "Move Away");
      const queued = page
        .locator(".sim-row", { hasText: "Move Away" })
        .filter({ hasText: "queued" })
        .first();
      await expect(queued).toBeVisible({ timeout: 120_000 });
      await queued.locator(".row-cancel").click();
      await waitForRowState(page, "Move Away", "cancelled");
      await waitForRowState(page, "Perpendicular Crossing", "succeeded");
      await expect(page.locator(".chip").first()).toContainText("All 2");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
