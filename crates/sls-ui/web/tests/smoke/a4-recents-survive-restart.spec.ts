import { expect, test } from "@playwright/test";
import { freePort, startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("A4: the most recent project auto-reopens after a server restart on the same fixed port", async ({ page }) => {
  const owned = await workspace("a4");
  try {
    const port = await freePort();
    const first = await startServer({ ...owned, port });
    try {
      await browse(page, first.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
    } finally {
      await first.stop();
    }
    const second = await startServer({ ...owned, port });
    try {
      await page.reload();
      await expect(page.locator(".switcher-name")).toHaveText("project", {
        timeout: 30_000,
      });
      await expect(page.locator(".empty-state h1")).toHaveText("No simulations yet");
    } finally {
      await second.stop();
    }
  } finally {
    await owned.dispose();
  }
});
