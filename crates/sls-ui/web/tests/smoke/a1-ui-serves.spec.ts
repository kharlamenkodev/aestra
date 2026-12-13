import { expect, test } from "@playwright/test";
import { ServedBrandResources } from "../fixtures/brandResources";
import { startServer } from "../fixtures/server";
import { browse, workspace } from "../helpers/ui";

test("A1: the served UI renders the brand, the open-project empty state, and the server identity", async ({ page }) => {
  const owned = await workspace("a1");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await expect(page.locator(".empty-state h1")).toHaveText("Open project");
      expect(await new ServedBrandResources().observed(page)).toEqual({
        logoSource: "/aestra-logo-dark.svg",
        logoLoaded: true,
        iconStatus: 200,
        iconType: "image/svg+xml",
        fallbackStatus: 200,
        fallbackType: "image/x-icon",
      });
      const footer = page.locator(".server-footer");
      await expect(footer).toContainText(`localhost:${new URL(server.baseUrl).port}`);
      await expect(footer).toContainText("server");
      await expect(footer).toContainText(
        `${server.serverId.slice(0, 4)}…${server.serverId.slice(-4)}`,
      );
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
