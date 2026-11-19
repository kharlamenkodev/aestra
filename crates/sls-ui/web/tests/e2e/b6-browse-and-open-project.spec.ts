import { expect, test } from "@playwright/test";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { browse, workspace } from "../helpers/ui";

test("B6: browsing from the home listing into a directory opens that project", async ({ page }) => {
  const owned = await workspace("b6");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      const dialog = page.getByRole("dialog", { name: "Open project" });
      const browser = dialog.locator(".browser");
      const crumbs = browser.getByTestId("breadcrumb");
      const home = crumbs.locator(".crumb").last();
      await expect(home).toBeVisible();
      await browser
        .getByRole("button", { name: path.basename(owned.root), exact: true })
        .click();
      await expect(crumbs).toContainText("sls-ui-b6-");
      await browser.getByRole("button", { name: "project", exact: true }).click();
      await expect(crumbs).toContainText("project");
      await browser.locator(".open-button", { hasText: "Open project" }).click();
      await expect(page.locator(".switcher-name")).toHaveText("project");
      await expect(page.locator(".empty-state h1")).toHaveText("No simulations yet");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
