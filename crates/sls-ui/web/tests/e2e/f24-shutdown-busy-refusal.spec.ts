import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, startScenario, workspace } from "../helpers/ui";

test("F24: shutdown while a job runs shows the busy refusal and leaves the job running", async ({ page }) => {
  const owned = await workspace("f24");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      const row = page.locator(".sim-row", { hasText: "Move Away" }).first();
      await expect(row.locator(".bar")).toBeVisible({ timeout: 120_000 });
      await page.locator(".settings-section .btn", { hasText: "Shutdown" }).click();
      await expect(page.locator(".settings-error")).toContainText("server_busy", {
        timeout: 30_000,
      });
      await expect(row.getByText(/running|succeeded/).first()).toBeVisible({
        timeout: 120_000,
      });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
