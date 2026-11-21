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

test("D17: Perpendicular Crossing runs end-to-end to succeeded", async ({ page }) => {
  const owned = await workspace("d17");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Perpendicular Crossing");
      await waitForRowState(page, "Perpendicular Crossing", "succeeded");
      await openDashboard(page, "Perpendicular Crossing");
      await expect(page.locator(".dash-title")).toContainText("Perpendicular Crossing — ");
      await expect(page.locator(".progress-counts")).toContainText("30 000");
      await expect(page.locator(".progress-counts")).toContainText("/ 30 000 ticks");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
