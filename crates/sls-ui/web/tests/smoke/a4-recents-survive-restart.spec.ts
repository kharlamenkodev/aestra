import { expect, type Page, test } from "@playwright/test";
import { ProjectOpening } from "../fixtures/openedProject";
import { freePort, startServer } from "../fixtures/server";
import { workspace } from "../helpers/ui";

type RestartObservation = {
  brand: string | undefined;
  dialogVisible: boolean;
  switcherName: string | undefined;
  reopenedName: string | undefined;
  emptyState: string | undefined;
};

class RestartedReopening {
  async observed(page: Page): Promise<RestartObservation> {
    const owned = await workspace("a4");
    try {
      const port = await freePort();
      const first = await startServer({ ...owned, port });
      const opened = await new ProjectOpening(page, owned.projectDir)
        .observed(first.baseUrl)
        .finally(() => first.stop());
      const second = await startServer({ ...owned, port });
      try {
        await page.reload();
        const switcher = page.locator(".switcher-name");
        await switcher.filter({ hasText: /^\s*project\s*$/ }).waitFor({ timeout: 30_000 });
        const empty = page.locator(".empty-state h1");
        await empty.filter({ hasText: "No jobs yet" }).waitFor({ timeout: 5_000 });
        return {
          ...opened,
          reopenedName: (await switcher.textContent())?.trim(),
          emptyState: (await empty.textContent())?.trim(),
        };
      } finally {
        await second.stop();
      }
    } finally {
      await owned.dispose();
    }
  }
}

test("A4: auto-reopens the most recent project after a server restart on the same fixed port", async ({ page }) => {
  expect(
    await new RestartedReopening().observed(page),
    "the most recent project must auto-reopen after a server restart on the same fixed port",
  ).toEqual({
    brand: "SLS UI",
    dialogVisible: true,
    switcherName: "project",
    reopenedName: "project",
    emptyState: "No jobs yet",
  });
});
