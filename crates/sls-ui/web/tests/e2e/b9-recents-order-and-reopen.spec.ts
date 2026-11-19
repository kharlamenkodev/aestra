import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, reopenPicker, workspace } from "../helpers/ui";

test("B9: the recents list is ordered most recent first and reopens the same project", async ({ page }) => {
  const owned = await workspace("b9");
  const firstDir = path.join(owned.root, "alpha");
  const secondDir = path.join(owned.root, "beta");
  fs.mkdirSync(firstDir);
  fs.mkdirSync(secondDir);
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, firstDir);
      await reopenPicker(page);
      await openProjectThroughPicker(page, secondDir);
      await reopenPicker(page);
      const recents = page.locator(".recents .recent-row");
      await expect(recents.nth(0)).toContainText("beta");
      await expect(recents.nth(1)).toContainText("alpha");
      await recents.nth(0).click();
      await expect(page.locator(".switcher-name")).toHaveText("beta");
      await expect(page.locator(".switcher-root")).toContainText(secondDir);
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
