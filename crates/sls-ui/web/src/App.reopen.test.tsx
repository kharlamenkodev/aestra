import {
  fireEvent,
  render,
  screen,
  waitForElementToBeRemoved,
  within,
} from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { MountedUi, RecentsRecord } from "./testing/mountedUi";
import { RequestJournal } from "./testing/requestJournal";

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

class AutoReopenedEmptyState {
  async observed(): Promise<{ emptyState: string | null }> {
    const recents = new RecentsRecord([RECENT]);
    const app = new MountedUi(<App />, (url) => this.serve(url));
    try {
      recents.occupy();
      const container = app.mount();
      try {
        const heading = await within(container).findByText("No jobs yet");
        return { emptyState: heading.textContent };
      } finally {
        app.release();
      }
    } finally {
      recents.release();
    }
  }

  private serve(url: string): Promise<Response> {
    if (url === "/v1/server") {
      return Promise.resolve(serverIdentity());
    }
    if (url === "/v1/health") {
      return Promise.resolve(healthy());
    }
    return Promise.resolve(openedProject(RECENT.root));
  }
}

class RecentRowReopening {
  async observed(): Promise<{ dialogGone: boolean; lastPostedRoot: string | undefined }> {
    const journal = new RequestJournal(
      window.sessionStorage,
      `sls-ui-test-journal:${crypto.randomUUID()}`,
    );
    const recents = new RecentsRecord([{ root: "/work/radio-study", name: "radio-study" }]);
    const app = new MountedUi(<App />, (url, init) => this.serve(url, init, journal));
    try {
      recents.occupy();
      const container = app.mount();
      try {
        const ui = within(container);
        await ui.findByText("No jobs yet");
        fireEvent.click(ui.getByRole("button", { name: /radio-study/ }));
        const dialog = await ui.findByRole("dialog", { name: "Open project" });
        fireEvent.click(
          within(dialog).getByRole("button", { name: /\/work\/radio-study/ }),
        );
        await waitForElementToBeRemoved(dialog);
        const posted = journal.entries();
        const last = posted[posted.length - 1];
        return {
          dialogGone: ui.queryByRole("dialog", { name: "Open project" }) === null,
          lastPostedRoot: last === undefined
            ? undefined
            : (JSON.parse(String(last[0])) as { root: string }).root,
        };
      } finally {
        app.release();
      }
    } finally {
      try {
        journal.release();
      } finally {
        recents.release();
      }
    }
  }

  private serve(
    url: string,
    init: RequestInit | undefined,
    journal: RequestJournal,
  ): Promise<Response> {
    if (url.startsWith("/v1/fs")) {
      return Promise.resolve(listing(RECENT.root, "/home/kharlamenko/projects"));
    }
    if (url === "/v1/server") {
      return Promise.resolve(serverIdentity());
    }
    if (url === "/v1/health") {
      return Promise.resolve(healthy());
    }
    const body = init?.body;
    journal.record([body === undefined || body === null ? null : String(body)]);
    const root = (JSON.parse(String(body)) as { root: string }).root;
    if (root !== "/work/radio-study") {
      throw new Error(`no mocked outcome for POST root ${root}`);
    }
    return Promise.resolve(openedProject(root));
  }
}

class FirstOpeningRecents {
  async observed(): Promise<unknown> {
    const recents = new RecentsRecord(null);
    const app = new MountedUi(<App />, (url, init) => this.serve(url, init));
    try {
      recents.occupy();
      const container = app.mount();
      try {
        const ui = within(container);
        fireEvent.click(await ui.findByRole("button", { name: "Open radio-study" }));
        await ui.findByText("No jobs yet");
        return JSON.parse(window.localStorage.getItem("sls-ui.recents") ?? "[]");
      } finally {
        app.release();
      }
    } finally {
      recents.release();
    }
  }

  private serve(url: string, init: RequestInit | undefined): Promise<Response> {
    if (url.startsWith("/v1/fs")) {
      return Promise.resolve(listing(RECENT.root, "/home/kharlamenko/projects"));
    }
    if (url === "/v1/server") {
      return Promise.resolve(serverIdentity());
    }
    if (url === "/v1/health") {
      return Promise.resolve(healthy());
    }
    const root = (JSON.parse(String(init?.body)) as { root: string }).root;
    if (root !== RECENT.root) {
      throw new Error(`no mocked outcome for POST root ${root}`);
    }
    return Promise.resolve(openedProject(root));
  }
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
    expect(
      await new AutoReopenedEmptyState().observed(),
      "the most recent project must auto-reopen to its empty job list",
    ).toEqual({ emptyState: "No jobs yet" });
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
    expect(
      await new RecentRowReopening().observed(),
      "clicking a recents row must open that project and close the picker",
    ).toEqual({ dialogGone: true, lastPostedRoot: "/work/radio-study" });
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
    expect(
      await new FirstOpeningRecents().observed(),
      "an opened project must be persisted under the recents key",
    ).toEqual([{ root: RECENT.root, name: "radio-study" }]);
  });
});
