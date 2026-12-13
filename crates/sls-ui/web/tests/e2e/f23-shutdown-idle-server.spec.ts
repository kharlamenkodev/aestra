import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("F23: shutdown from the UI drains an idle server and the UI reports it stopped", async ({ page }) => {
  const owned = await workspace("f23");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await page.locator(".settings-section .btn", { hasText: "Shutdown" }).click();
      await expect(page.locator(".stopped-state h1")).toHaveText("Aestra server stopped", {
        timeout: 30_000,
      });
      await expect(page.locator(".stopped-state")).toContainText("aestra ui");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
