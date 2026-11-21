import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import {
  browse,
  openDashboard,
  openProjectThroughPicker,
  startScenario,
  waitForRowState,
  workspace,
} from "../helpers/ui";

/**
 * The retired `sls export` subcommand used to be exercised here; since its
 * removal this test verifies the copied UUID through the currently supported
 * surface instead: the public job route must resolve the same UUID to the
 * real completed job, and the job-owned CSV artifact must carry the
 * unit-bearing header and one row per committed tick under the project. The
 * closed dashboard's last in-flight poll still occupies the single-threaded
 * server, so the health drain below waits for it before the API lookups.
 */
test("E21: Copy Job ID places the UUID on the clipboard and the UUID opens the completed job's CSV", async ({ page, context }) => {
  const owned = await workspace("e21");
  try {
    const server = await startServer(owned);
    try {
      await context.grantPermissions(["clipboard-read", "clipboard-write"], {
        origin: new URL(server.baseUrl).origin,
      });
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      await waitForRowState(page, "Move Away", "succeeded");
      await openDashboard(page, "Move Away");
      await page.locator(".dash-copy").click();
      await expect(page.locator(".dash-copy")).toHaveText("Copied", { timeout: 10_000 });
      const jobId = await page.evaluate(() => navigator.clipboard.readText());
      await page.close();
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
      const projectResponse = await fetch(`${server.baseUrl}/v1/projects`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ root: owned.projectDir }),
      });
      const project = (await projectResponse.json()) as { id: string };
      const detailResponse = await fetch(
        `${server.baseUrl}/v1/projects/${project.id}/jobs/${jobId}`,
      );
      const detail = await detailResponse.json();
      const csvPath = path.join(owned.projectDir, ".sls", "jobs", `${jobId}.csv`);
      const lines = fs
        .readFileSync(csvPath, "utf8")
        .split("\r\n")
        .filter((line) => line.length > 0);
      const metadata = lines.filter((line) => line.startsWith("# ")).length;
      const header = lines[metadata] ?? "";
      expect({
        detail: detailResponse.status,
        state: (detail as { state: string }).state,
        copied: jobId,
        header: header.includes("snr_db [dB]"),
        rows: lines.length - metadata - 1,
      }).toEqual({
        detail: 200,
        state: "succeeded",
        copied: (detail as { id: string }).id,
        header: true,
        rows: 20_000,
      });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
