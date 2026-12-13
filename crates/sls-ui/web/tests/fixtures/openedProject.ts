import type { Page } from "@playwright/test";
import * as os from "node:os";
import * as path from "node:path";

export type OpeningObservation = {
  brand: string | undefined;
  dialogVisible: boolean;
  switcherName: string | undefined;
};

/**
 * Owns one project-opening workflow through the browser picker: navigation,
 * the picker dialog, the directory walk, and the open action. Every wait is
 * event-based with the same bounds the original assertions used; the observed
 * texts are returned for the caller's single assertion.
 */
export class ProjectOpening {
  constructor(
    private readonly page: Page,
    private readonly projectDir: string,
  ) {}

  async observed(baseUrl: string): Promise<OpeningObservation> {
    const name = path.basename(this.projectDir);
    await this.page.goto(baseUrl);
    const brand = this.page.getByRole("img", { name: "Aestra" });
    await brand.waitFor({ timeout: 5_000 });
    const dialog = this.page.getByRole("dialog", { name: "Open project" });
    if (!(await dialog.isVisible())) {
      await this.page.locator(".switcher").click();
    }
    await dialog.waitFor({ timeout: 5_000 });
    const dialogVisible = await dialog.isVisible();
    const relative = path.relative(os.homedir(), this.projectDir);
    for (const segment of relative.split(path.sep)) {
      await dialog.getByRole("button", { name: segment, exact: true }).first().click();
    }
    await dialog.locator(".open-button", { hasText: `Open ${name}` }).click();
    const switcher = this.page.locator(".switcher-name");
    await switcher.filter({ hasText: new RegExp(`^\\s*${name}\\s*$`) }).waitFor({ timeout: 5_000 });
    return {
      brand: (await brand.getAttribute("alt")) ?? undefined,
      dialogVisible,
      switcherName: (await switcher.textContent())?.trim(),
    };
  }
}
