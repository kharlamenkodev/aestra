import {
  fireEvent,
  render,
  screen,
  waitForElementToBeRemoved,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
});

const RECENT = {
  root: "/home/kharlamenko/projects/radio-study",
  name: "radio-study",
};

function openedProject(root: string): Response {
  return new Response(
    JSON.stringify({
      record_version: 1,
      id: "9f2b1c4e-7a3d-4e5f-9c8a-2b1d4e6f7a09",
      root,
      created_at: "2026-01-01T00:00:00Z",
    }),
    { status: 200, headers: { "Content-Type": "application/json" } },
  );
}

function problem(status: number, code: string, detail: string): Response {
  return new Response(JSON.stringify({ status, code, detail }), {
    status,
    headers: { "Content-Type": "application/problem+json" },
  });
}

function missingProject(): Response {
  return problem(422, "invalid_project_root", "project root must be a directory");
}

function serverIdentity(): Response {
  return new Response(
    JSON.stringify({ server_id: "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d" }),
    { status: 200, headers: { "Content-Type": "application/json" } },
  );
}

function healthy(): Response {
  return new Response(
    JSON.stringify({
      status: "ready",
      server_id: "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d",
    }),
    { status: 200, headers: { "Content-Type": "application/json" } },
  );
}

function lifecycleFetch(outcome: () => Response): void {
  fetchMock.mockImplementation((url) => {
    const path = String(url);
    if (path === "/v1/server") {
      return Promise.resolve(serverIdentity());
    }
    if (path === "/v1/health") {
      return Promise.resolve(healthy());
    }
    return Promise.resolve(outcome());
  });
}

function listing(path: string, parent: string | null): Response {
  return new Response(
    JSON.stringify({
      path,
      parent,
      entries: [{ name: "radio-study", is_dir: true }],
    }),
    { status: 200, headers: { "Content-Type": "application/json" } },
  );
}

function routeFetch(outcomes: Record<string, () => Response>): string[] {
  const posted: string[] = [];
  fetchMock.mockImplementation((url, init) => {
    if (String(url).startsWith("/v1/fs")) {
      return Promise.resolve(listing(RECENT.root, "/home/kharlamenko/projects"));
    }
    if (String(url) === "/v1/server") {
      return Promise.resolve(serverIdentity());
    }
    if (String(url) === "/v1/health") {
      return Promise.resolve(healthy());
    }
    const root = (JSON.parse(String(init?.body)) as { root: string }).root;
    posted.push(root);
    const outcome = outcomes[root];
    if (outcome === undefined) {
      throw new Error(`no mocked outcome for POST root ${root}`);
    }
    return Promise.resolve(outcome());
  });
  return posted;
}

async function clickRecentRow(
  dialog: HTMLElement,
  root: string,
): Promise<void> {
  const row = within(dialog).getByRole("button", { name: new RegExp(root) });
  fireEvent.click(row);
}

describe("App auto-reopen", () => {
  it("auto_reopens_the_most_recent_project_on_load", async () => {
    window.localStorage.setItem("sls-ui.recents", JSON.stringify([RECENT]));
    lifecycleFetch(() => openedProject(RECENT.root));

    render(<App />);

    expect(await screen.findByText("No simulations yet")).toBeInTheDocument();
  });

  it("falls_back_to_the_picker_when_the_recent_project_directory_is_gone", async () => {
    window.localStorage.setItem("sls-ui.recents", JSON.stringify([RECENT]));
    lifecycleFetch(missingProject);

    render(<App />);

    expect(
      await screen.findByText("project root must be a directory"),
    ).toBeInTheDocument();
  });

  it("forgets_the_recent_project_when_its_directory_is_gone", async () => {
    window.localStorage.setItem("sls-ui.recents", JSON.stringify([RECENT]));
    lifecycleFetch(missingProject);

    render(<App />);
    await screen.findByText("project root must be a directory");

    expect(window.localStorage.getItem("sls-ui.recents")).toBe("[]");
  });

  it("keeps_the_recent_project_when_the_failure_is_not_a_missing_root", async () => {
    window.localStorage.setItem("sls-ui.recents", JSON.stringify([RECENT]));
    lifecycleFetch(() => problem(500, "job_storage_error", "project storage unavailable"));

    render(<App />);
    await screen.findByText("project storage unavailable");

    expect(window.localStorage.getItem("sls-ui.recents")).toBe(
      JSON.stringify([RECENT]),
    );
  });

  it("opens_a_project_from_the_recents_list", async () => {
    const posted = routeFetch({
      "/work/radio-study": () => openedProject("/work/radio-study"),
    });
    window.localStorage.setItem(
      "sls-ui.recents",
      JSON.stringify([{ root: "/work/radio-study", name: "radio-study" }]),
    );

    render(<App />);
    await screen.findByText("No simulations yet");
    fireEvent.click(screen.getByRole("button", { name: /radio-study/ }));
    const dialog = await screen.findByRole("dialog", { name: "Open project" });
    await clickRecentRow(dialog, "/work/radio-study");
    await waitForElementToBeRemoved(dialog);

    expect({
      dialogGone: screen.queryByRole("dialog", { name: "Open project" }) === null,
      lastPostedRoot: posted[posted.length - 1],
    }).toEqual({ dialogGone: true, lastPostedRoot: "/work/radio-study" });
  });

  it("shows_the_error_when_a_recent_click_fails", async () => {
    const STORAGE_FAILURE = "project storage unavailable";
    routeFetch({
      "/work/missing": missingProject,
      "/work/radio-study": () => problem(500, "job_storage_error", STORAGE_FAILURE),
    });
    window.localStorage.setItem(
      "sls-ui.recents",
      JSON.stringify([
        { root: "/work/missing", name: "missing" },
        { root: "/work/radio-study", name: "radio-study" },
      ]),
    );

    render(<App />);
    const dialog = await screen.findByRole("dialog", { name: "Open project" });
    await clickRecentRow(dialog, "/work/radio-study");

    expect(await within(dialog).findByText(STORAGE_FAILURE)).toBeInTheDocument();
  });

  it("remembers_an_opened_project_under_the_recents_key", async () => {
    routeFetch({ [RECENT.root]: () => openedProject(RECENT.root) });

    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Open radio-study" }));
    await screen.findByText("No simulations yet");

    expect(
      JSON.parse(window.localStorage.getItem("sls-ui.recents") ?? "[]"),
    ).toEqual([{ root: RECENT.root, name: "radio-study" }]);
  });
});
