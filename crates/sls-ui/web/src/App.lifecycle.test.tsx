// @vitest-environment-options {"url": "http://localhost:8935/"}
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

const BOOT_ID = "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d";

const PROJECT_ROOT = "/home/kharlamenko/projects/radio-study";

const JOB_ID = "aaaa1111-11d4-4a5e-9b6c-7d8e9f0a7777";

let serverDead = false;

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
  serverDead = false;
  vi.useRealTimers();
});

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function serveLiveServer(url: RequestInfo | URL, init?: RequestInit): Promise<Response> {
  const path = String(url);
  if (serverDead) {
    return Promise.reject(new TypeError("fetch failed: connection refused"));
  }
  if (path === "/v1/health") {
    return Promise.resolve(json({ status: "ready", server_id: BOOT_ID }));
  }
  if (path === "/v1/server") {
    return Promise.resolve(json({ server_id: BOOT_ID }));
  }
  if (path === "/v1/projects" && init?.method === "POST") {
    return Promise.resolve(
      json({
        record_version: 1,
        id: "project-1",
        root: PROJECT_ROOT,
        created_at: "2026-01-01T00:00:00Z",
      }),
    );
  }
  if (path === "/v1/projects/project-1/jobs") {
    return Promise.resolve(
      json({
        items: [{
          id: JOB_ID,
          state: "running",
          admission_sequence: 4,
          created_at: "2026-11-18T09:14:02",
          progress: { completed_points: 1, total_points: 10 },
        }],
        next_cursor: null,
      }),
    );
  }
  if (path === "/v1/server/shutdown" && init?.method === "POST") {
    return Promise.resolve(json({ server_id: BOOT_ID, state: "draining" }, 202));
  }
  return Promise.reject(new Error(`unmocked request: ${path}`));
}

function openRecentProject(): void {
  window.localStorage.setItem(
    "sls-ui.recents",
    JSON.stringify([{ root: PROJECT_ROOT, name: "radio-study" }]),
  );
  window.localStorage.setItem(
    "sls-ui.presets",
    JSON.stringify({ [JOB_ID]: "Alpha" }),
  );
}

describe("App server lifecycle", () => {
  it("renders_the_server_identity_in_the_footer", async () => {
    fetchMock.mockImplementation(serveLiveServer);
    const { container } = render(<App />);

    await screen.findByText(/3f2a…c91d/);

    expect(container.querySelector(".server-footer")).toHaveTextContent(
      "localhost:8935 · server 3f2a…c91d",
    );
  });

  it("shuts_down_an_idle_server_and_shows_the_stopped_state", async () => {
    fetchMock.mockImplementation(serveLiveServer);
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Shutdown" }));
    serverDead = true;

    const heading = await screen.findByRole("heading", {
      name: "SLS UI server stopped",
    });

    expect(heading.parentElement).toHaveTextContent("sls ui");
  });

  it("renders_the_busy_refusal_and_keeps_the_jobs_running", async () => {
    fetchMock.mockImplementation((url, init) => {
      if (String(url) === "/v1/server/shutdown" && init?.method === "POST") {
        return Promise.resolve(
          json(
            {
              status: 409,
              code: "server_busy",
              detail: "2 jobs are still queued or running",
              title: "server_busy",
            },
            409,
          ),
        );
      }
      return serveLiveServer(url, init);
    });
    openRecentProject();
    render(<App />);
    await screen.findByText("Alpha");
    fireEvent.click(screen.getByRole("button", { name: "Shutdown" }));
    const refusal = await screen.findByText(/server_busy/);

    expect({
      refusalText: refusal.textContent,
      jobStillListed: screen.queryByText("Alpha") !== null,
      connectionUntouched: screen.queryByText("Cannot reach the local server") === null
        && document.querySelector(".server-footer") !== null,
    }).toEqual({
      refusalText: "server_busy: 2 jobs are still queued or running",
      jobStillListed: true,
      connectionUntouched: true,
    });
  });

  it("shows_the_connection_banner_when_the_server_dies_at_startup", async () => {
    serverDead = true;
    fetchMock.mockImplementation(serveLiveServer);
    render(<App />);

    const banner = await screen.findByText("Cannot reach the local server");

    expect(banner.parentElement).toHaveTextContent("Retry");
  });

  it("shows_the_banner_when_a_live_server_dies_mid_session", async () => {
    vi.useFakeTimers();
    fetchMock.mockImplementation(serveLiveServer);
    render(<App />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    serverDead = true;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });

    expect(screen.getByText("Cannot reach the local server")).toBeInTheDocument();
  });

  it("retries_and_recovers_when_the_server_returns", async () => {
    fetchMock.mockImplementation(serveLiveServer);
    serverDead = true;
    render(<App />);
    await screen.findByText("Cannot reach the local server");
    serverDead = false;
    fireEvent.click(screen.getByRole("button", { name: "Retry" }));

    await screen.findByText(/3f2a…c91d/);

    expect(screen.queryByText("Cannot reach the local server")).toBeNull();
  });

  it("stops_polling_in_the_stopped_state", async () => {
    vi.useFakeTimers();
    openRecentProject();
    fetchMock.mockImplementation(serveLiveServer);
    render(<App />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    fireEvent.click(screen.getByRole("button", { name: "Shutdown" }));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    const healthCalls = () =>
      fetchMock.mock.calls.filter(([url]) => String(url) === "/v1/health").length;
    const jobCalls = () =>
      fetchMock.mock.calls.filter(([url]) => String(url).endsWith("/jobs")).length;
    const healthBefore = healthCalls();
    const jobsBefore = jobCalls();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(3000);
    });

    expect({
      healthPollsAfterStop: healthCalls() - healthBefore,
      jobPollsAfterStop: jobCalls() - jobsBefore,
      stoppedHeadingShown: screen.queryByRole("heading", {
        name: "SLS UI server stopped",
      }) !== null,
    }).toEqual({
      healthPollsAfterStop: 0,
      jobPollsAfterStop: 0,
      stoppedHeadingShown: true,
    });
  });
});
