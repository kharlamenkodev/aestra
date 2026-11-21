import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JobDetail, JobSummary } from "./api";
import { App } from "./App";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

const PROJECT_ROOT = "/home/kharlamenko/projects/radio-study";

const JOB_ALPHA = "aaaa1111-11d4-4a5e-9b6c-7d8e9f0a7777";

const JOB_BETA = "bbbb2222-22d4-4a5e-9b6c-7d8e9f0a8888";

let releaseBeta: ((response: Response) => void) | null = null;

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
  releaseBeta = null;
});

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function summary(id: string, admissionSequence: number, label: string): JobSummary {
  return {
    id,
    state: "running",
    admission_sequence: admissionSequence,
    created_at: `2026-11-18T09:1${admissionSequence}:02`,
    progress: { completed_points: 1, total_points: 10 },
    scenario_label: label,
  };
}

function detail(id: string, admissionSequence: number, label: string): JobDetail {
  return {
    id,
    project_id: "project-1",
    state: "running",
    admission_sequence: admissionSequence,
    cancellation_requested: false,
    progress: { completed_points: 1, total_points: 10 },
    created_at: `2026-11-18T09:1${admissionSequence}:02`,
    configuration: { kind: "link.uma-los.timeline" },
    provenance: { engine_version: "sls/0.1" },
    record_version: 1,
    scenario_label: label,
  };
}

function serveProjectWithTwoJobs(): void {
  window.localStorage.setItem(
    "sls-ui.recents",
    JSON.stringify([{ root: PROJECT_ROOT, name: "radio-study" }]),
  );
  fetchMock.mockImplementation((url) => {
    const path = String(url);
    if (path === "/v1/health") {
      return Promise.resolve(
        json({ status: "ready", server_id: "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d" }),
      );
    }
    if (path === "/v1/server") {
      return Promise.resolve(
        json({ server_id: "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d" }),
      );
    }
    if (path === "/v1/projects") {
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
          items: [summary(JOB_ALPHA, 4, "Alpha"), summary(JOB_BETA, 5, "Beta")],
          next_cursor: null,
        }),
      );
    }
    if (path === `/v1/projects/project-1/jobs/${JOB_ALPHA}`) {
      return Promise.resolve(json(detail(JOB_ALPHA, 4, "Alpha")));
    }
    if (path === `/v1/projects/project-1/jobs/${JOB_BETA}`) {
      return new Promise<Response>((resolve) => {
        releaseBeta = resolve;
      });
    }
    return Promise.reject(new Error(`unmocked request: ${path}`));
  });
}

describe("App dashboard selection", () => {
  it("clears_the_previous_job_when_the_selected_row_changes", async () => {
    serveProjectWithTwoJobs();
    const { container } = render(<App />);
    fireEvent.click(await screen.findByText("Alpha"));
    await screen.findByRole("button", { name: /aaaa…7777/ });
    fireEvent.click(screen.getByText("Beta"));
    await waitFor(() => {
      if (releaseBeta === null) {
        throw new Error("the beta job detail was not requested");
      }
    });
    const whileLoading = {
      previousCopyGone: screen.queryByRole("button", { name: /aaaa…7777/ }) === null,
      previousTitleGone: container.querySelector(".dash-title") === null,
    };
    const release = releaseBeta;
    if (release === null) {
      throw new Error("the beta job detail was not requested");
    }
    release(json(detail(JOB_BETA, 5, "Beta")));
    await screen.findByRole("button", { name: /bbbb…8888/ });

    expect({
      previousCopyGoneWhileLoading: whileLoading.previousCopyGone,
      previousTitleGoneWhileLoading: whileLoading.previousTitleGone,
      loadedTitle: container.querySelector(".dash-title")?.textContent,
    }).toEqual({
      previousCopyGoneWhileLoading: true,
      previousTitleGoneWhileLoading: true,
      loadedTitle: "Beta — 2026-11-18 09:15",
    });
  });

  it("renders_run_information_without_the_provenance_block", async () => {
    serveProjectWithTwoJobs();
    const { container } = render(<App />);
    fireEvent.click(await screen.findByText("Alpha"));
    await screen.findByRole("button", { name: /aaaa…7777/ });
    const bodies = Array.from(container.querySelectorAll(".dash-pre"), (node) => node.textContent);

    expect(
      bodies,
      "the dashboard must render the resolved configuration only; the provenance block must never appear",
    ).toEqual([
      JSON.stringify({ kind: "link.uma-los.timeline" }, null, 2),
    ]);
  });
});
