import { expect, type Page, test } from "@playwright/test";
import { ProjectOpening } from "../fixtures/openedProject";
import { startServer } from "../fixtures/server";
import { launchScenarioJob, openProject } from "../helpers/sls";
import { workspace } from "../helpers/ui";

type LifecycleObservation = {
  brand: string | undefined;
  dialogVisible: boolean;
  switcherName: string | undefined;
  emptyState: string | undefined;
  crossingWhileQueued: string;
  runningBarVisible: boolean;
  runningMeta: string | null;
  crossingAfterCancel: string;
  runningTerminal: string | null;
};

class QueuedLifecycle {
  async observed(page: Page): Promise<LifecycleObservation> {
    const owned = await workspace("c11");
    try {
      const server = await startServer(owned);
      try {
        const opened = await new ProjectOpening(page, owned.projectDir).observed(server.baseUrl);
        const empty = page.locator(".empty-state h1");
        await empty.filter({ hasText: "No jobs yet" }).waitFor({ timeout: 5_000 });
        const emptyState = (await empty.textContent())?.trim();
        const projectId = await openProject(server.baseUrl, owned.projectDir);
        await launchScenarioJob(server.baseUrl, projectId, "move-away");
        await launchScenarioJob(server.baseUrl, projectId, "perpendicular-crossing");
        const crossing = page.locator(".sim-row", { hasText: "Perpendicular Crossing" }).first();
        await crossing.filter({ hasText: "queued" }).waitFor({ timeout: 30_000 });
        const crossingWhileQueued = (await crossing.textContent()) ?? "";
        const running = page.locator(".sim-row", { hasText: "Move Away" }).first();
        const bar = running.locator(".bar");
        await bar.waitFor({ timeout: 120_000 });
        const runningBarVisible = await bar.isVisible();
        const meta = running.locator(".sim-meta.mono");
        await meta.filter({ hasText: "ticks · running" }).waitFor({ timeout: 5_000 });
        const runningMeta = await meta.textContent();
        await crossing.locator(".row-cancel").click();
        await crossing.filter({ hasText: "cancelled" }).waitFor({ timeout: 5_000 });
        const crossingAfterCancel = (await crossing.textContent()) ?? "";
        const terminal = running.getByText("succeeded").first();
        await terminal.waitFor({ timeout: 120_000 });
        return {
          ...opened,
          emptyState,
          crossingWhileQueued,
          runningBarVisible,
          runningMeta,
          crossingAfterCancel,
          runningTerminal: await terminal.textContent(),
        };
      } finally {
        await server.stop();
      }
    } finally {
      await owned.dispose();
    }
  }
}

test("C11: shows a run queued behind a running job as queued, then running with a progress bar, then succeeded", async ({ page }) => {
  expect(
    await new QueuedLifecycle().observed(page),
    "a run queued behind the single evaluation worker must show queued, then running, then its terminal state",
  ).toEqual({
    brand: "Aestra",
    dialogVisible: true,
    switcherName: "project",
    emptyState: "No jobs yet",
    crossingWhileQueued: expect.stringContaining("queued"),
    runningBarVisible: true,
    runningMeta: expect.stringContaining("ticks · running"),
    crossingAfterCancel: expect.stringContaining("cancelled"),
    runningTerminal: expect.stringContaining("succeeded"),
  });
});
