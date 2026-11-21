import { type BrowserContext, expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { sls } from "../helpers/sls";
import { browse, openProjectThroughPicker, startScenario, workspace } from "../helpers/ui";

const TINY_ELEMENT_CONFIGURATION = `schema_version = 1
kind = "antenna.element.evaluate"
[model]
id = "3gpp-element"
[direction]
zenith_deg = 122.5
azimuth_deg = 32.5
`;

test("C13: closing the tab never stops a run, and a CLI-submitted job appears in the UI", async ({ browser }) => {
  const owned = await workspace("c13");
  let context: BrowserContext | undefined;
  try {
    context = await browser.newContext();
    const server = await startServer(owned);
    try {
      const page = await context.newPage();
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      await expect(
        page.locator(".sim-row", { hasText: "Move Away" }).first().locator(".bar"),
      ).toBeVisible({ timeout: 120_000 });
      await page.close();

      const reopened = await context.newPage();
      await browse(reopened, server.baseUrl);
      await expect(reopened.locator(".switcher-name")).toHaveText("project");
      const moved = reopened.locator(".sim-row", { hasText: "Move Away" }).first();
      await expect(moved.getByText(/running|succeeded/).first()).toBeVisible({
        timeout: 120_000,
      });
      await expect(moved.getByText("succeeded").first()).toBeVisible({ timeout: 120_000 });

      // The CLI's bounded submission wait cannot outwait a queued position, so the
      // tiny job is submitted once the queue has drained; it must then appear in
      // the UI within one polling interval.
      fs.writeFileSync(
        path.join(owned.projectDir, "sls.toml"),
        TINY_ELEMENT_CONFIGURATION,
      );
      const cli = await sls(["run", "--config", "sls.toml"], owned);
      expect(cli.code).toBe(0);
      // The CLI job is the only row named exactly "Timeline" (Move Away rows carry
      // the preset label), and it must be a NEW row reaching succeeded.
      const cliRow = reopened
        .locator(".sim-row")
        .filter({ has: reopened.getByText("Timeline", { exact: true }) });
      await expect(reopened.locator(".sim-row")).toHaveCount(2, { timeout: 30_000 });
      await expect(cliRow.locator(".sim-state")).toHaveText("succeeded", {
        timeout: 30_000,
      });
      await reopened.close();
    } finally {
      await server.stop();
    }
  } finally {
    try {
      await context?.close();
    } finally {
      await owned.dispose();
    }
  }
});
