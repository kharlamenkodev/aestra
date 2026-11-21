import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import {
  browse,
  openDashboard,
  openProjectThroughPicker,
  startScenario,
  waitForRowState,
  workspace,
} from "../helpers/ui";

test("E20: the dashboard renders the derived name, timestamps, preset, project, and job UUID", async ({ page }) => {
  const owned = await workspace("e20");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await startScenario(page, "Move Away");
      await waitForRowState(page, "Move Away", "succeeded");
      await openDashboard(page, "Move Away");
      await expect(page.locator(".dash-title")).toHaveText(
        /Move Away — \d{4}-\d{2}-\d{2} \d{2}:\d{2}/,
      );
      await expect(page.locator(".dash-badge")).toHaveText("SUCCEEDED");
      await expect(page.locator(".dash-subtitle")).toContainText("Preset: Move Away");
      await expect(page.locator(".dash-subtitle")).toContainText(
        "workload link.uma-los.timeline",
      );
      await expect(page.locator(".dash-subtitle")).toContainText("30 kHz SCS");
      const grid = page.locator(".meta-grid");
      await expect(grid).toContainText("CREATED");
      await expect(grid).toContainText("STARTED");
      await expect(grid).toContainText("FINISHED");
      await expect(grid.locator(".meta-value.mono")).toHaveText(owned.projectDir);
      const shortId = await page.locator(".dash-copy").innerText();
      await expect(shortId).toMatch(/^[0-9a-f]{4}…[0-9a-f]{4} ⧉ Copy Job ID$/);
      await expect(
        page.locator(".dash-pre"),
        "the dashboard must render the resolved configuration only; the provenance block must never appear",
      ).toHaveCount(1);
      await expect(
        page.locator(".dash-details", { hasText: "Provenance" }),
        "no provenance section may be rendered in the served UI",
      ).toHaveCount(0);
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
