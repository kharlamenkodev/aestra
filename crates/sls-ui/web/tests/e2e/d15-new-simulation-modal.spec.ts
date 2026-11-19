import { expect, test } from "@playwright/test";
import { startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, workspace } from "../helpers/ui";

test("D15: the New Simulation modal shows exactly two preset cards with fixed metadata", async ({ page }) => {
  const owned = await workspace("d15");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      await page.locator(".new-simulation").click();
      const modal = page.locator(".modal-frame");
      await expect(modal.locator(".pcard")).toHaveCount(2);
      const moveAway = modal.locator(".pcard", { hasText: "Move Away" });
      await expect(moveAway.locator(".tag")).toHaveText([
        "link.uma-los.timeline",
        "20 000 ticks",
        "10 s",
      ]);
      await expect(moveAway.locator(".preset-path")).toContainText(
        "UE [100,0,1.5] → [200,0,1.5] · 10 m/s",
      );
      const crossing = modal.locator(".pcard", { hasText: "Perpendicular Crossing" });
      await expect(crossing.locator(".tag")).toHaveText([
        "link.uma-los.timeline",
        "30 000 ticks",
        "30 s",
      ]);
      await expect(crossing.locator(".preset-path")).toContainText(
        "UE [100,−150,1.5] → [100,+150,1.5] · 10 m/s",
      );
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
