import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import {
  browse,
  openDashboard,
  openProjectThroughPicker,
  startScenario,
  waitForRowState,
  workspace,
} from "../helpers/ui";

test("D18: cancelling a running Move Away job reaches the cancelled terminal state and badge", async ({ page }) => {
  const owned = await workspace("d18");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      const row = page.locator(".sim-row", { hasText: "Move Away" }).first();
      await expect(row.locator(".bar")).toBeVisible({ timeout: 120_000 });
      await row.locator(".row-cancel").click();
      await waitForRowState(page, "Move Away", "cancelled");
      await expect(page.locator(".chip").first()).toContainText("All 1");
      await expect(page.locator(".chip").filter({ hasText: "Cancelled 1" })).toBeVisible();
      await openDashboard(page, "Move Away");
      await expect(page.locator(".dash-badge")).toHaveText("CANCELLED");
      await expect(page.locator(".error-card")).toHaveCount(0);
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
