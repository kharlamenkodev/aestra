import { expect, type Page } from "@playwright/test";
import * as fs from "node:fs";
import * as os from "node:os";
import * as path from "node:path";

export type Workspace = {
  root: string;
  projectDir: string;
  runtimeDir: string;
  dispose: () => Promise<void>;
};

export async function workspace(prefix: string): Promise<Workspace> {
  // The picker starts at the user's home, so private projects must live under it.
  const root = fs.mkdtempSync(path.join(os.homedir(), `.sls-ui-${prefix}-`));
  const projectDir = path.join(root, "project");
  const runtimeDir = path.join(root, "runtime");
  fs.mkdirSync(projectDir, { recursive: true });
  return {
    root,
    projectDir,
    runtimeDir,
    dispose: async () => {
      fs.rmSync(root, { recursive: true, force: true });
    },
  };
}

export async function browse(page: Page, baseUrl: string): Promise<void> {
  await page.goto(baseUrl);
  await expect(page).toHaveTitle("Aestra");
  await expect(page.getByRole("img", { name: "Aestra" })).toBeVisible();
}

export async function openProjectThroughPicker(
  page: Page,
  projectDir: string,
): Promise<void> {
  const name = path.basename(projectDir);
  const dialog = page.getByRole("dialog", { name: "Open project" });
  if (!(await dialog.isVisible().catch(() => false))) {
    await page.locator(".switcher").click();
  }
  await expect(dialog).toBeVisible();
  const relative = path.relative(os.homedir(), projectDir);
  for (const segment of relative.split(path.sep)) {
    await dialog.getByRole("button", { name: segment, exact: true }).first().click();
  }
  await dialog.locator(".open-button", { hasText: `Open ${name}` }).click();
  await expect(page.locator(".switcher-name")).toHaveText(name);
}

export async function reopenPicker(page: Page): Promise<void> {
  await page.locator(".switcher").click();
  await expect(page.getByRole("dialog", { name: "Open project" })).toBeVisible();
}

export async function startScenario(page: Page, name: string): Promise<void> {
  await page.locator(".new-simulation").click();
  const card = page.locator(".pcard", { hasText: name });
  await expect(card).toBeVisible();
  await card.locator(".start").click();
}

export async function waitForRowState(
  page: Page,
  name: string,
  state: string,
): Promise<void> {
  const row = page.locator(".sim-row", { hasText: name }).first();
  await expect(row.getByText(state).first()).toBeVisible({ timeout: 120_000 });
}

export async function openDashboard(page: Page, name: string): Promise<void> {
  const row = page.locator(".sim-row", { hasText: name }).first();
  // The list re-renders every second; retry the click until the dashboard mounts.
  await expect(async () => {
    await row.click();
    await expect(page.locator(".dash")).toBeVisible({ timeout: 3_000 });
  }).toPass({ timeout: 60_000 });
}
