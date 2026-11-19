import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { browse, workspace } from "../helpers/ui";

test("B10: a missing recent project falls back to the picker on load", async ({ page }) => {
  const owned = await workspace("b10");
  const missing = `${owned.root}-gone`;
  await page.addInitScript((root) => {
    window.localStorage.setItem(
      "sls-ui.recents",
      JSON.stringify([{ root, name: "gone-project" }]),
    );
  }, missing);
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      const dialog = page.getByRole("dialog", { name: "Open project" });
      await expect(dialog).toBeVisible({ timeout: 30_000 });
      await expect(dialog.locator(".picker-error")).toContainText("No such file or directory");
      await expect(page.locator(".switcher-name")).toHaveText("Open project");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
