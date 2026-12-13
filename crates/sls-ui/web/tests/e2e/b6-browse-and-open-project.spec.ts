import { expect, type Page, test } from "@playwright/test";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { workspace } from "../helpers/ui";

type BrowsedObservation = {
  brand: string | undefined;
  homeCrumbVisible: boolean;
  crumbsAtRoot: string | null;
  crumbsAtProject: string | null;
  switcherName: string | undefined;
  emptyState: string | undefined;
};

class DirectoryBrowsing {
  constructor(private readonly prefix: string) {}

  async observed(page: Page): Promise<BrowsedObservation> {
    const owned = await workspace(this.prefix);
    try {
      const server = await startServer(owned);
      try {
        await page.goto(server.baseUrl);
        const brand = page.getByRole("img", { name: "Aestra" });
        await brand.waitFor({ timeout: 5_000 });
        const dialog = page.getByRole("dialog", { name: "Open project" });
        const browser = dialog.locator(".browser");
        const crumbs = browser.getByTestId("breadcrumb");
        const home = crumbs.locator(".crumb").last();
        await home.waitFor({ timeout: 5_000 });
        const homeCrumbVisible = await home.isVisible();
        await browser
          .getByRole("button", { name: path.basename(owned.root), exact: true })
          .click();
        await crumbs.filter({ hasText: `sls-ui-${this.prefix}-` }).waitFor({ timeout: 5_000 });
        const crumbsAtRoot = await crumbs.textContent();
        await browser.getByRole("button", { name: "project", exact: true }).click();
        await crumbs.filter({ hasText: "project" }).waitFor({ timeout: 5_000 });
        const crumbsAtProject = await crumbs.textContent();
        await browser.locator(".open-button", { hasText: "Open project" }).click();
        const switcher = page.locator(".switcher-name");
        await switcher.filter({ hasText: /^\s*project\s*$/ }).waitFor({ timeout: 5_000 });
        const empty = page.locator(".empty-state h1");
        await empty.filter({ hasText: "No jobs yet" }).waitFor({ timeout: 5_000 });
        return {
          brand: (await brand.getAttribute("alt")) ?? undefined,
          homeCrumbVisible,
          crumbsAtRoot,
          crumbsAtProject,
          switcherName: (await switcher.textContent())?.trim(),
          emptyState: (await empty.textContent())?.trim(),
        };
      } finally {
        await server.stop();
      }
    } finally {
      await owned.dispose();
    }
  }
}

test("B6: browsing from the home listing into a directory opens that project", async ({ page }) => {
  expect(
    await new DirectoryBrowsing("b6").observed(page),
    "browsing from the home listing into a directory must open that project",
  ).toEqual({
    brand: "Aestra",
    homeCrumbVisible: true,
    crumbsAtRoot: expect.stringContaining("sls-ui-b6-"),
    crumbsAtProject: expect.stringContaining("project"),
    switcherName: "project",
    emptyState: "No jobs yet",
  });
});
