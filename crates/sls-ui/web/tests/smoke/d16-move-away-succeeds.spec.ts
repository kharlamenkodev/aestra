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

test("D16: Move Away succeeds with the derived name, full progress, and the frozen configuration", async ({ page }) => {
  const owned = await workspace("d16");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      await waitForRowState(page, "Move Away", "succeeded");
      await openDashboard(page, "Move Away");
      await expect(page.locator(".dash-title")).toContainText("Move Away — ");
      await expect(page.locator(".progress-counts")).toContainText("20 000");
      await expect(page.locator(".progress-counts")).toContainText("/ 20 000 ticks");
      const frozen = page
        .locator(".dash-details", { hasText: "Resolved configuration" })
        .locator(".dash-pre");
      await expect(frozen).toContainText("\"carrier_hz\": 3500000000");
      await expect(frozen).toContainText("\"kind\": \"link.uma-los.timeline\"");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
