import { expect, test } from "@playwright/test";
import { freePort, startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("A5: a killed server shows a readable connection error and Retry reconnects", async ({ page }) => {
  const owned = await workspace("a5");
  try {
    const port = await freePort();
    const first = await startServer({ ...owned, port });
    try {
      await browse(page, first.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
    } finally {
      // SIGKILL the process group: the server must look dead, not draining.
      await first.kill();
    }
    const banner = page.locator(".conn-banner");
    await expect(banner).toContainText("Cannot reach the local server", {
      timeout: 30_000,
    });
    const second = await startServer({ ...owned, port });
    try {
      await banner.locator(".btn", { hasText: "Retry" }).click();
      await expect(banner).toBeHidden({ timeout: 30_000 });
      await expect(page.locator(".switcher-name")).toHaveText("project");
    } finally {
      await second.stop();
    }
  } finally {
    await owned.dispose();
  }
});
