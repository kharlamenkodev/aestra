import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { openProject, submitFailedJob, waitForTerminalJobs } from "../helpers/sls";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

const JOB_COUNT = 105; // beyond the API's default page of 100

test("C14: more than one page of jobs is traversed without losing rows", async ({ page }) => {
  const owned = await workspace("c14");
  try {
    const server = await startServer(owned);
    try {
      const projectId = await openProject(server.baseUrl, owned.projectDir);
      for (let index = 0; index < JOB_COUNT; index += 1) {
        await submitFailedJob(server.baseUrl, projectId);
      }
      await waitForTerminalJobs(server.baseUrl, projectId, JOB_COUNT);
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await expect(page.locator(".chip").first()).toContainText(`All ${JOB_COUNT}`, {
        timeout: 60_000,
      });
      await expect(page.locator(".sim-row")).toHaveCount(JOB_COUNT, { timeout: 60_000 });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
