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

test("D20: Two UEs runs end-to-end to succeeded", async ({ page }) => {
  const owned = await workspace("d20");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Two UEs");
      await waitForRowState(page, "Two UEs", "succeeded");
      await openDashboard(page, "Two UEs");
      await expect(page.locator(".dash-title")).toContainText("Two UEs — ");
      await expect(page.locator(".progress-counts")).toContainText("20 000");
      await expect(page.locator(".progress-counts")).toContainText("/ 20 000 ticks");
      const ueCard = page.locator(".meta-card", { hasText: "UE COUNT" });
      await expect(ueCard.locator(".meta-value")).toHaveText("2 UEs");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
