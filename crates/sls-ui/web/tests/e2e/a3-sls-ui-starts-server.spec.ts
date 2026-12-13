import { expect, test } from "@playwright/test";
import * as path from "node:path";
import { startUi } from "../fixtures/server";
import { browse, workspace } from "../helpers/ui";

test("A3: sls ui starts the shared server, prints the address, and opens the browser at it", async ({ page }) => {
  const owned = await workspace("a3");
  const stubDir = path.join(owned.root, "browser-stub");
  try {
    const launch = await startUi({ ...owned, stubDir });
    try {
      expect(launch.announced).toBe(`Aestra UI: ${launch.baseUrl}`);
      expect(launch.opened).toBe(launch.baseUrl);
      await browse(page, launch.baseUrl);
      await expect(page.locator(".server-footer")).toContainText(
        `server ${launch.serverId.slice(0, 4)}…${launch.serverId.slice(-4)}`,
      );
    } finally {
      await launch.stop();
    }
  } finally {
    await owned.dispose();
  }
});
