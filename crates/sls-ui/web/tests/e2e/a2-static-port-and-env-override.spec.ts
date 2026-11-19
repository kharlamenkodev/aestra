import { expect, test } from "@playwright/test";
import { freePort, startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("A2: the configured port binds and the environment override wins", async ({ page }) => {
  const owned = await workspace("a2");
  try {
    const configured = await freePort();
    const override = await freePort();
    // A configured port alone binds and serves the UI.
    const configuredOnly = await startServer({ ...owned, port: configured });
    try {
      await browse(page, configuredOnly.baseUrl);
      await expect(page.locator(".server-footer")).toContainText(
        `localhost:${configured}`,
      );
    } finally {
      await configuredOnly.stop();
    }
    // The environment override wins over the configured port.
    const server = await startServer({
      ...owned,
      port: configured,
      env: { SLS_PORT: String(override) },
    });
    try {
      await browse(page, server.baseUrl);
      await expect(page.locator(".server-footer")).toContainText(`localhost:${override}`);
      await openProjectThroughPicker(page, owned.projectDir);
      await expect(page.locator(".switcher-name")).toHaveText("project");
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
