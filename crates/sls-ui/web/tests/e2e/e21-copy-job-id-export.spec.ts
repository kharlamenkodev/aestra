import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { sls } from "../helpers/sls";
import {
  browse,
  openDashboard,
  openProjectThroughPicker,
  startPreset,
  waitForRowState,
  workspace,
} from "../helpers/ui";

test("E21: Copy Job ID places the UUID on the clipboard and sls export succeeds with it", async ({ page, context }) => {
  const owned = await workspace("e21");
  try {
    const server = await startServer(owned);
    try {
      await context.grantPermissions(["clipboard-read", "clipboard-write"], {
        origin: new URL(server.baseUrl).origin,
      });
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startPreset(page, "Move Away");
      await waitForRowState(page, "Move Away", "succeeded");
      await openDashboard(page, "Move Away");
      await page.locator(".dash-copy").click();
      await expect(page.locator(".dash-copy")).toHaveText("Copied", { timeout: 10_000 });
      const jobId = await page.evaluate(() => navigator.clipboard.readText());
      await page.close();
      // The closed dashboard's last in-flight poll still occupies the single-threaded
      // server; wait until it drains before the deadline-bound CLI export.
      await expect
        .poll(
          async () => {
            try {
              return (await fetch(`${server.baseUrl}/v1/health`)).status;
            } catch {
              return 0;
            }
          },
          { timeout: 30_000 },
        )
        .toBe(200);
      const exported = await sls(["export", jobId, "--format", "csv"], owned);
      const csv = path.join(owned.projectDir, `${jobId}.csv`);
      expect({
        code: exported.code,
        stderr: exported.stderr,
        csv: fs.existsSync(csv),
      }).toEqual({ code: 0, stderr: "", csv: true });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
