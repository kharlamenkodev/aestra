import { expect, type Locator, type Page, test } from "@playwright/test";
import { ProjectOpening } from "../fixtures/openedProject";
import { startServer } from "../fixtures/server";
import { workspace } from "../helpers/ui";

type DashboardObservation = {
  brand: string | undefined;
  dialogVisible: boolean;
  switcherName: string | undefined;
  title: string | undefined;
  badge: string | undefined;
  subtitle: string;
  grid: string;
  projectRoot: string | undefined;
  projectRootIsWorkspace: boolean;
  shortId: string;
  resolvedBlocks: number;
  provenanceSections: number;
};

class DashboardIdentity {
  constructor(private readonly page: Page) {}

  async observed(): Promise<DashboardObservation> {
    const owned = await workspace("e20");
    try {
      const server = await startServer(owned);
      try {
        const opened = await new ProjectOpening(this.page, owned.projectDir)
          .observed(server.baseUrl);
        await this.page.locator(".new-simulation").click();
        const card = this.page.locator(".pcard", { hasText: "Move Away" });
        await card.waitFor({ timeout: 5_000 });
        await card.locator(".start").click();
        const row = this.page.locator(".sim-row", { hasText: "Move Away" }).first();
        await row.getByText("succeeded").first().waitFor({ timeout: 120_000 });
        await this.mountDashboard(row);
        const badge = this.page.locator(".dash-badge");
        await badge.filter({ hasText: "SUCCEEDED" }).waitFor({ timeout: 5_000 });
        return {
          ...opened,
          title: (await this.page.locator(".dash-title").textContent())?.trim(),
          badge: (await badge.textContent())?.trim(),
          subtitle: (await this.page.locator(".dash-subtitle").textContent()) ?? "",
          grid: (await this.page.locator(".meta-grid").textContent()) ?? "",
          projectRoot: (await this.page.locator(".meta-grid .meta-value.mono").textContent())
            ?.trim(),
          projectRootIsWorkspace: (await this.page
            .locator(".meta-grid .meta-value.mono")
            .textContent())?.trim() === owned.projectDir,
          shortId: await this.page.locator(".dash-copy").innerText(),
          resolvedBlocks: await this.page.locator(".dash-pre").count(),
          provenanceSections: await this.page
            .locator(".dash-details", { hasText: "Provenance" })
            .count(),
        };
      } finally {
        await server.stop();
      }
    } finally {
      await owned.dispose();
    }
  }

  private async mountDashboard(row: Locator): Promise<void> {
    const deadline = Date.now() + 60_000;
    for (;;) {
      try {
        await row.click({ timeout: 3_000 });
        await this.page.locator(".dash").waitFor({ timeout: 3_000 });
        return;
      } catch (cause) {
        if (Date.now() >= deadline) {
          throw cause;
        }
      }
    }
  }
}

test("E20: renders the derived name, timestamps, scenario, project, and job UUID on the dashboard", async ({ page }) => {
  expect(
    await new DashboardIdentity(page).observed(),
    "the dashboard must render the derived name, timestamps, scenario subtitle, project root, and job UUID, and never a provenance block",
  ).toEqual({
    brand: "Aestra",
    dialogVisible: true,
    switcherName: "project",
    title: expect.stringMatching(/Move Away — \d{4}-\d{2}-\d{2} \d{2}:\d{2}/),
    badge: "SUCCEEDED",
    subtitle: expect.stringMatching(
      /^(?=.*Scenario: Move Away)(?=.*workload link\.uma-los\.timeline)(?=.*30 kHz SCS)/,
    ),
    grid: expect.stringMatching(/^(?=.*CREATED)(?=.*STARTED)(?=.*FINISHED)/),
    projectRoot: expect.stringMatching(/\/\.sls-ui-e20-[^/]+\/project$/),
    projectRootIsWorkspace: true,
    shortId: expect.stringMatching(/^[0-9a-f]{4}…[0-9a-f]{4} ⧉ Copy Job ID$/),
    resolvedBlocks: 1,
    provenanceSections: 0,
  });
});
