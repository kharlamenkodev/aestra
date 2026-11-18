import { beforeEach, describe, expect, it } from "vitest";
import { loadRecents, remember } from "./recents";

beforeEach(() => {
  window.localStorage.clear();
});

describe("recents", () => {
  it("remembers_an_opened_project_in_recents_newest_first", () => {
    window.localStorage.setItem(
      "sls-ui.recents",
      JSON.stringify([{ root: "/work/calibration", name: "calibration" }]),
    );

    remember({ root: "/work/radio-study", name: "radio-study" });

    expect(loadRecents().map((recent) => recent.root)).toEqual([
      "/work/radio-study",
      "/work/calibration",
    ]);
  });

  it("caps_the_recent_projects_list_at_ten", () => {
    for (let index = 0; index < 12; index += 1) {
      remember({ root: `/work/project-${index}`, name: `project-${index}` });
    }

    expect(loadRecents()).toHaveLength(10);
  });
});
