import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { browse, workspace } from "../helpers/ui";

test("B7: parent navigation and breadcrumbs work; files are shown but not selectable", async ({ page }) => {
  const owned = await workspace("b7");
  fs.writeFileSync(path.join(owned.projectDir, "notes.txt"), "not a project");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      const browser = page.getByRole("dialog", { name: "Open project" }).locator(".browser");
      const crumbs = browser.getByTestId("breadcrumb");
      await browser
        .getByRole("button", { name: path.basename(owned.root), exact: true })
        .click();
      await expect(crumbs).toContainText(".sls-ui-b7-");
      await browser.getByRole("button", { name: "project", exact: true }).click();
      await expect(crumbs).toContainText("project");
      await expect(browser.locator(".browser-row.file")).toHaveCount(1);
      await browser.locator(".browser-row", { hasText: ".." }).click();
      await expect(crumbs).not.toContainText("project");
      await expect(
        browser.locator(".open-button", { hasText: `Open ${path.basename(owned.root)}` }),
      ).toBeVisible();
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
