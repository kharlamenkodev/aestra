import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

type ScenarioMetadata = {
  id: string;
  label: string;
  description: string;
  tags: string[];
  tick_count: number;
  ue_count: number;
};

function tickChip(tickCount: number): string {
  return `${String(tickCount).replace(/\B(?=(\d{3})+(?!\d))/g, " ")} ticks`;
}

function ueChip(ueCount: number): string {
  return `${ueCount} UE${ueCount === 1 ? "" : "s"}`;
}

test("D15: the New Simulation modal lists exactly the scenarios served by the catalog", async ({ page }) => {
  const owned = await workspace("d15");
  try {
    const server = await startServer(owned);
    try {
      const catalog =
        (await (await fetch(`${server.baseUrl}/v1/scenarios`)).json()) as ScenarioMetadata[];
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await page.locator(".new-simulation").click();
      const modal = page.locator(".modal-frame");
      await expect(modal.locator(".pcard")).toHaveCount(catalog.length);
      for (const scenario of catalog) {
        const card = modal.locator(".pcard", { hasText: scenario.label });
        await expect(card).toBeVisible();
        await expect(card.locator(".tag")).toHaveText([
          ...scenario.tags,
          tickChip(scenario.tick_count),
          ueChip(scenario.ue_count),
        ]);
        await expect(card.locator(".preset-desc")).toHaveText(scenario.description);
        await expect(card.locator(".scenario-preview")).toHaveCount(1);
        const previewBox = await card.locator(".scenario-preview").boundingBox();
        const nameBox = await card.locator(".preset-name").boundingBox();
        expect(previewBox?.y ?? Infinity).toBeLessThan(nameBox?.y ?? 0);
      }
      const cardTops = await Promise.all(
        catalog.map(async (scenario) =>
          Math.round(
            (await modal.locator(".pcard", { hasText: scenario.label }).boundingBox())?.y ?? -1,
          )
        ),
      );
      expect(cardTops).toEqual(cardTops.map(() => cardTops[0]));
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
