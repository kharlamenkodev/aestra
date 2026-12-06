import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JobDetail, ResolvedConfiguration } from "../api";
import { Dashboard } from "./Dashboard";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

const JOB_ID = "a1f9b2c3-11d4-4a5e-9b6c-7d8e9f0a77e2";

const PROJECT_ROOT = "/home/kharlamenko/projects/radio-study";

const CONFIGURATION: ResolvedConfiguration = {
  kind: "link.uma-los.timeline",
  radio: { subcarrier_spacing_hz: 15000 },
  ue_count: 2,
};

const PROVENANCE = { engine_version: "sls/0.1" };

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
  vi.unstubAllGlobals();
  vi.stubGlobal("fetch", fetchMock);
  vi.restoreAllMocks();
  vi.useRealTimers();
  delete (document as Partial<Document>).execCommand;
});

function snapshot(overrides: Partial<JobDetail> = {}): JobDetail {
  return {
    id: JOB_ID,
    project_id: "project-1",
    state: "running",
    admission_sequence: 1,
    cancellation_requested: false,
    progress: { completed_points: 12300, total_points: 30000 },
    created_at: "2026-11-18T09:14:02",
    started_at: "2026-11-18T09:14:03",
    configuration: CONFIGURATION,
    provenance: PROVENANCE,
    record_version: 1,
    ...overrides,
  };
}

function serve(body: JobDetail): void {
  fetchMock.mockImplementation(() =>
    Promise.resolve(
      new Response(JSON.stringify(body), {
        status: 200,
        headers: { "Content-Type": "application/json" },
      }),
    )
  );
}

function dashboard(container: HTMLElement): HTMLElement | null {
  return container.querySelector(".dash");
}

function metaValue(root: ParentNode, label: string): string | null {
  const card = Array.from(root.querySelectorAll(".meta-card")).find(
    (node) => node.querySelector(".meta-label")?.textContent === label,
  );
  return card?.querySelector(".meta-value")?.textContent ?? null;
}

const RUNNING_DETAIL: JobDetail = {
  id: JOB_ID,
  project_id: "project-1",
  state: "running",
  admission_sequence: 1,
  cancellation_requested: false,
  progress: { completed_points: 12300, total_points: 30000 },
  created_at: "2026-11-18T09:14:02",
  started_at: "2026-11-18T09:14:03",
  configuration: CONFIGURATION,
  provenance: PROVENANCE,
  record_version: 1,
};

const TERMINAL_DETAIL: JobDetail = {
  id: JOB_ID,
  project_id: "project-1",
  state: "succeeded",
  admission_sequence: 1,
  cancellation_requested: false,
  progress: { completed_points: 30000, total_points: 30000 },
  created_at: "2026-11-18T09:14:02",
  started_at: "2026-11-18T09:14:03",
  finished_at: "2026-11-18T09:24:03",
  configuration: CONFIGURATION,
  provenance: PROVENANCE,
  record_version: 1,
};

interface PollObservation {
  started: number;
  resumed: number;
  badge: string | null;
  counts: string | null;
}

class HeldJobFeed {
  constructor(
    private readonly polling: JobDetail,
    private readonly terminal: JobDetail,
  ) {}

  async observed(): Promise<PollObservation> {
    let releasePolling!: (response: Response) => void;
    let releaseTerminal!: (response: Response) => void;
    const pending = [
      new Promise<Response>((resolve) => {
        releasePolling = resolve;
      }),
      new Promise<Response>((resolve) => {
        releaseTerminal = resolve;
      }),
    ];
    const log = `held-job-feed.requests.${crypto.randomUUID()}`;
    const previous = globalThis.fetch;
    const container = document.createElement("div");
    let view: { unmount: () => void } | undefined;
    let clock = false;
    let stubbed = false;
    try {
      document.body.appendChild(container);
      vi.useFakeTimers();
      clock = true;
      vi.stubGlobal("fetch", (input: RequestInfo | URL) => {
        const recorded = window.localStorage.getItem(log) ?? "";
        const served = recorded === "" ? 0 : recorded.split("\n").length;
        const gate = pending[served];
        if (gate === undefined) {
          throw new Error(`more job polls than staged: ${String(input)}`);
        }
        window.localStorage.setItem(
          log,
          recorded === "" ? String(input) : `${recorded}\n${String(input)}`,
        );
        return gate;
      });
      stubbed = true;
      view = render(
        <Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />,
        { container },
      );
      await vi.advanceTimersByTimeAsync(3_000);
      const requested = window.localStorage.getItem(log) ?? "";
      const started = requested === "" ? 0 : requested.split("\n").length;
      releasePolling(
        new Response(JSON.stringify(this.polling), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        }),
      );
      await vi.advanceTimersByTimeAsync(1_000);
      const polled = window.localStorage.getItem(log) ?? "";
      const resumed = polled === "" ? 0 : polled.split("\n").length;
      releaseTerminal(
        new Response(JSON.stringify(this.terminal), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        }),
      );
      vi.useRealTimers();
      clock = false;
      await screen.findByText("SUCCEEDED");
      return {
        started,
        resumed,
        badge: container.querySelector(".dash-badge")?.textContent ?? null,
        counts: container.querySelector(".progress-counts")?.textContent ?? null,
      };
    } finally {
      try {
        view?.unmount();
      } finally {
        try {
          container.remove();
        } finally {
          try {
            if (clock) {
              vi.useRealTimers();
            }
          } finally {
            try {
              if (stubbed) {
                vi.stubGlobal("fetch", previous);
              }
            } finally {
              window.localStorage.removeItem(log);
            }
          }
        }
      }
    }
  }
}

describe("Dashboard", () => {
  it("renders_and_resumes_polling_after_a_fetch_that_outlives_several_intervals", async () => {
    expect(
      await new HeldJobFeed(RUNNING_DETAIL, TERMINAL_DETAIL).observed(),
      "polling must resume after an outliving fetch and render the terminal snapshot",
    ).toEqual({
      started: 1,
      resumed: 2,
      badge: "SUCCEEDED",
      counts: "30 000 / 30 000 ticks",
    });
  });

  it("renders_the_identity_timestamps_and_project_from_the_snapshot", async () => {
    serve(snapshot());
    const { container } = render(
      <Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />,
    );
    await screen.findByText(PROJECT_ROOT);
    const dash = dashboard(container);

    expect(
      dash === null ? null : {
        title: dash.querySelector(".dash-title")?.textContent,
        badge: dash.querySelector(".dash-badge")?.textContent,
        shortId: dash.querySelector(".dash-copy")?.textContent,
        created: metaValue(dash, "CREATED"),
        started: metaValue(dash, "STARTED"),
        ueCount: metaValue(dash, "UE COUNT"),
        project: metaValue(dash, "PROJECT"),
      },
    ).toEqual({
      title: "Timeline — 2026-11-18 09:14",
      badge: "RUNNING",
      shortId: "a1f9…77e2 ⧉ Copy Job ID",
      created: "Nov 18, 2026 · 09:14:02",
      started: "09:14:03 · +1 s later",
      ueCount: "2 UEs",
      project: PROJECT_ROOT,
    });
  });

  it("omits_the_ue_card_when_the_snapshot_carries_no_frozen_count", async () => {
    serve(snapshot({ configuration: { kind: "link.uma-los.timeline" } }));
    render(<Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />);
    await screen.findByText(PROJECT_ROOT);

    expect(screen.queryByText("UE COUNT")).toBeNull();
  });

  it("omits_optional_timestamps_that_the_snapshot_does_not_carry", async () => {
    serve(snapshot({ started_at: undefined }));
    render(<Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />);
    await screen.findByText(PROJECT_ROOT);

    expect(screen.queryByText("STARTED")).toBeNull();
  });

  it("renders_the_resolved_configuration_and_never_the_provenance_block", async () => {
    serve(snapshot());
    const { container } = render(
      <Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />,
    );
    await screen.findByText("Resolved configuration");
    const bodies = Array.from(container.querySelectorAll(".dash-pre"), (node) => node.textContent);

    expect(
      bodies,
      "the dashboard must render the resolved configuration only; the provenance block must never appear",
    ).toEqual([
      JSON.stringify(CONFIGURATION, null, 2),
    ]);
  });

  it("renders_the_structured_error_card_for_a_failed_job", async () => {
    serve(snapshot({
      state: "failed",
      error: { code: "worker_evaluation_failed", message: "tick 42 rejected" },
    }));
    const { container } = render(
      <Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />,
    );
    await screen.findByText("worker_evaluation_failed");
    const card = container.querySelector(".error-card");

    expect(
      card === null ? null : {
        code: card.querySelector(".error-code")?.textContent,
        message: card.querySelector(".error-message")?.textContent,
      },
    ).toEqual({
      code: "worker_evaluation_failed",
      message: "tick 42 rejected",
    });
  });

  it("copies_the_full_job_id_to_the_clipboard", async () => {
    serve(snapshot());
    const written: string[] = [];
    const fakeClipboard = { writeText: (text: string) => Promise.resolve(written.push(text)) };
    vi.stubGlobal("navigator", { ...navigator, clipboard: fakeClipboard });
    render(<Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />);
    const button = await screen.findByRole("button", { name: /Copy Job ID/ });
    fireEvent.click(button);
    await screen.findByRole("button", { name: "Copied" });

    expect(written).toEqual([JOB_ID]);
  });

  it("falls_back_to_the_textarea_when_the_clipboard_api_is_missing", async () => {
    serve(snapshot());
    vi.stubGlobal("navigator", { ...navigator, clipboard: undefined });
    let captured = "";
    const execCommand = vi.fn<typeof document.execCommand>(() => {
      captured = document.querySelector("textarea")?.value ?? "";
      return true;
    });
    document.execCommand = execCommand;
    render(<Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />);
    const button = await screen.findByRole("button", { name: /Copy Job ID/ });
    fireEvent.click(button);
    await screen.findByRole("button", { name: "Copied" });

    expect({
      command: execCommand.mock.calls.map((call) => call[0]),
      textareaValue: captured,
    }).toEqual({ command: ["copy"], textareaValue: JOB_ID });
  });

  it("shows_the_cancel_button_only_for_active_jobs", async () => {
    serve(snapshot());
    render(<Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />);
    const cancel = await screen.findByRole("button", { name: /Cancel/ });
    fireEvent.click(cancel);
    await vi.waitFor(() => {
      if (!fetchMock.mock.calls.some((call) => String(call[0]).endsWith("/cancel"))) {
        throw new Error("the cancel request was not issued");
      }
    });
    const request = fetchMock.mock.calls.find((call) => String(call[0]).endsWith("/cancel"));

    expect(
      request === undefined ? null : {
        url: String(request[0]),
        method: request[1]?.method ?? null,
      },
    ).toEqual({
      url: `/v1/projects/project-1/jobs/${JOB_ID}/cancel`,
      method: "POST",
    });
  });

  it("omits_the_cancel_button_for_a_terminal_job", async () => {
    serve(snapshot({ state: "succeeded", finished_at: "2026-11-18T09:15:02" }));
    render(<Dashboard projectId="project-1" jobId={JOB_ID} projectRoot={PROJECT_ROOT} />);
    await screen.findByText(PROJECT_ROOT);

    expect(screen.queryByRole("button", { name: /Cancel/ })).toBeNull();
  });
});
