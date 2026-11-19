import { expect, test } from "@playwright/test";
import * as fs from "node:fs";
import * as path from "node:path";
import { startServer } from "../fixtures/server";
import { browse, openProjectThroughPicker, reopenPicker, workspace } from "../helpers/ui";

test("B8: a recent project that is missing or a file produces a readable inline error", async ({ page }) => {
  const owned = await workspace("b8");
  try {
    const server = await startServer(owned);
    try {
      await browse(page, server.baseUrl);
      await openProjectThroughPicker(page, owned.projectDir);
      fs.rmSync(owned.projectDir, { recursive: true, force: true });
      await reopenPicker(page);
      await page
        .getByRole("dialog", { name: "Open project" })
        .locator(".recent-row", { hasText: "project" })
        .click();
      await expect(page.locator(".picker-error")).toContainText("No such file or directory", {
        timeout: 30_000,
      });
      await expect(page.getByRole("dialog", { name: "Open project" })).toBeVisible();
      // The non-directory half: a recent that names a file reports readably too.
      const file = path.join(owned.root, "notes.txt");
      fs.writeFileSync(file, "not a project");
      await page.evaluate(
        (fileRoot) => {
          const raw = window.localStorage.getItem("sls-ui.recents") ?? "[]";
          const recents: { root: string; name: string }[] = JSON.parse(raw);
          recents.unshift({ root: fileRoot, name: "notes.txt" });
          window.localStorage.setItem("sls-ui.recents", JSON.stringify(recents));
        },
        file,
      );
      // The recents list is read at render time; reopen the picker to re-read it.
      await page
        .getByRole("dialog", { name: "Open project" })
        .locator(".picker-close")
        .click();
      await reopenPicker(page);
      await page
        .getByRole("dialog", { name: "Open project" })
        .locator(".recent-row", { hasText: "notes.txt" })
        .click();
      await expect(page.locator(".picker-error")).toContainText("must be a directory", {
        timeout: 30_000,
      });
    } finally {
      await server.stop();
    }
  } finally {
    await owned.dispose();
  }
});
