import { fireEvent, render, screen } from "@testing-library/react";
import { act } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { JobState, JobSummary } from "../api";
import { SimulationList } from "./SimulationList";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
  vi.useRealTimers();
});

function job(
  id: string,
  state: JobState,
  admissionSequence: number,
  completed = 0,
  total = 0,
): JobSummary {
  return {
    id,
    state,
    admission_sequence: admissionSequence,
    created_at: new Date(2026, 10, 18, 9, 14 + admissionSequence).toISOString(),
    progress: { completed_points: completed, total_points: total },
  };
}

function page(items: JobSummary[], nextCursor: string | null = null): Response {
  return new Response(JSON.stringify({ items, next_cursor: nextCursor }), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
}

function seedPresets(presets: Record<string, string>) {
  window.localStorage.setItem("sls-ui.presets", JSON.stringify(presets));
}

function rowNames(container: HTMLElement): string[] {
  return Array.from(container.querySelectorAll(".sim-name"), (node) => node.textContent ?? "");
}

function snapshotResponse(snapshot: JobSummary, status: number): Response {
  return new Response(JSON.stringify(snapshot), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function refused(status: number, code: string, detail: string): Response {
  return new Response(JSON.stringify({ status, code, detail, title: code }), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

describe("SimulationList", () => {
  it("renders_jobs_in_admission_order_with_state_labels", async () => {
    seedPresets({ "job-1": "Alpha", "job-2": "Beta", "job-3": "Gamma" });
    fetchMock.mockResolvedValueOnce(
      page([
        job("job-1", "succeeded", 1),
        job("job-2", "failed", 2),
        job("job-3", "running", 3, 2, 7),
      ]),
    );
    const { container } = render(<SimulationList projectId="project-1" />);

    await screen.findByText("failed");

    expect(rowNames(container)).toEqual(["Alpha", "Beta", "Gamma"]);
  });

  it("labels_each_row_with_its_state", async () => {
    fetchMock.mockResolvedValueOnce(
      page([job("job-1", "succeeded", 1), job("job-2", "cancelled", 2)]),
    );
    render(<SimulationList projectId="project-1" />);

    await screen.findByText("cancelled");

    expect(screen.getByText("succeeded")).toBeInTheDocument();
  });

  it("renders_the_workload_meta_line_with_the_local_time", async () => {
    fetchMock.mockResolvedValueOnce(page([job("job-1", "succeeded", 1)]));
    render(<SimulationList projectId="project-1" />);

    const meta = await screen.findByText("timeline · Nov 18, 09:15");

    expect(meta).toBeInTheDocument();
  });

  it("shows_a_progress_bar_with_the_completed_percentage_for_active_jobs", async () => {
    fetchMock.mockResolvedValueOnce(page([job("job-1", "running", 1, 12_300, 30_000)]));
    render(<SimulationList projectId="project-1" />);

    const fill = await screen.findByText("12 300 / 30 000 ticks · running");

    expect((fill.previousElementSibling as HTMLElement).firstElementChild).toHaveStyle({
      width: "41%",
    });
  });

  it("filters_the_list_by_state_chip_and_keeps_counts_over_the_whole_list", async () => {
    seedPresets({ "job-1": "Alpha", "job-2": "Beta", "job-3": "Gamma" });
    fetchMock.mockResolvedValueOnce(
      page([
        job("job-1", "succeeded", 1),
        job("job-2", "failed", 2),
        job("job-3", "succeeded", 3),
      ]),
    );
    const { container } = render(<SimulationList projectId="project-1" />);

    fireEvent.click(await screen.findByText("Failed 1"));

    expect(rowNames(container)).toEqual(["Beta"]);
  });

  it("keeps_the_chip_counts_over_the_whole_list_after_filtering", async () => {
    fetchMock.mockResolvedValueOnce(
      page([
        job("job-1", "succeeded", 1),
        job("job-2", "failed", 2),
        job("job-3", "succeeded", 3),
      ]),
    );
    render(<SimulationList projectId="project-1" />);

    fireEvent.click(await screen.findByText("Failed 1"));
    await screen.findByText("Timeline");

    expect(screen.getByText("All 3")).toBeInTheDocument();
  });

  it("shows_the_queued_state_label_when_no_ticks_have_streamed", async () => {
    fetchMock.mockResolvedValueOnce(page([job("job-1", "queued", 1, 0, 0)]));
    render(<SimulationList projectId="project-1" />);

    const label = await screen.findByText("queued");

    expect(label).toBeInTheDocument();
  });

  it("renders_no_progress_bar_for_a_zero_total_queued_job", async () => {
    fetchMock.mockResolvedValueOnce(page([job("job-1", "queued", 1, 0, 0)]));
    const { container } = render(<SimulationList projectId="project-1" />);

    await screen.findByText("queued");

    expect(container.querySelector(".bar")).toBeNull();
  });

  it("shows_jobs_submitted_outside_the_ui", async () => {
    fetchMock.mockResolvedValueOnce(page([job("job-1", "queued", 1, 0, 30)]));
    render(<SimulationList projectId="project-1" />);

    const name = await screen.findByText("Timeline");

    expect(name).toBeInTheDocument();
  });

  it("renders_cancel_only_for_queued_and_running_rows", async () => {
    fetchMock.mockResolvedValueOnce(
      page([
        job("job-1", "queued", 1),
        job("job-2", "running", 2, 1, 7),
        job("job-3", "succeeded", 3),
        job("job-4", "failed", 4),
        job("job-5", "cancelled", 5),
      ]),
    );
    render(<SimulationList projectId="project-1" />);

    await screen.findByText("succeeded");

    expect(screen.getAllByRole("button", { name: "■ Cancel" })).toHaveLength(2);
  });

  it("requests_cancellation_for_a_queued_job_and_disables_the_button_in_flight", async () => {
    fetchMock
      .mockResolvedValueOnce(page([job("job-1", "queued", 1)]))
      .mockImplementation(
        (input) =>
          String(input).endsWith("/cancel")
            ? new Promise<Response>(() => {})
            : Promise.resolve(page([job("job-1", "queued", 1)])),
      );
    const { container } = render(<SimulationList projectId="project-1" />);

    fireEvent.click(await screen.findByRole("button", { name: "■ Cancel" }));

    const call = fetchMock.mock.calls[1];
    expect({
      url: call?.[0],
      method: call?.[1]?.method,
      body: call?.[1]?.body,
      disabled: (container.querySelector(".row-cancel") as HTMLButtonElement).disabled,
    }).toEqual({
      url: "/v1/projects/project-1/jobs/job-1/cancel",
      method: "POST",
      body: "{}",
      disabled: true,
    });
  });

  it("accepts_the_running_cancellation_accepted_response_without_error", async () => {
    let resolveCancel: (response: Response) => void = () => {};
    fetchMock.mockImplementation((input) =>
      String(input).endsWith("/cancel")
        ? new Promise<Response>((resolve) => {
          resolveCancel = resolve;
        })
        : Promise.resolve(page([job("job-1", "running", 1, 1, 7)]))
    );
    const { container } = render(<SimulationList projectId="project-1" />);

    const cancel = await screen.findByRole("button", { name: "■ Cancel" });
    const enabledBeforeClick = !(cancel as HTMLButtonElement).disabled;
    fireEvent.click(cancel);
    const call = fetchMock.mock.calls[1];
    await act(async () => {
      resolveCancel(snapshotResponse(job("job-1", "running", 1, 1, 7), 202));
    });
    await screen.findByText("1 / 7 ticks · running");

    expect({
      enabledBeforeClick,
      url: call?.[0],
      method: call?.[1]?.method,
      contentType: (call?.[1]?.headers as Record<string, string>)["Content-Type"],
      body: call?.[1]?.body,
      refused: container.querySelector(".sim-error") !== null,
    }).toEqual({
      enabledBeforeClick: true,
      url: "/v1/projects/project-1/jobs/job-1/cancel",
      method: "POST",
      contentType: "application/json",
      body: "{}",
      refused: false,
    });
  });

  it("shows_the_structured_error_when_cancellation_is_refused", async () => {
    fetchMock.mockImplementation((input) =>
      String(input).endsWith("/cancel")
        ? Promise.resolve(refused(404, "unknown_job", "no such job"))
        : Promise.resolve(page([job("job-1", "queued", 1)]))
    );
    render(<SimulationList projectId="project-1" />);

    fireEvent.click(await screen.findByRole("button", { name: "■ Cancel" }));

    expect(await screen.findByText("no such job")).toBeInTheDocument();
  });
  it("keeps_terminal_rows_without_a_cancel_button", async () => {
    fetchMock.mockResolvedValueOnce(
      page([
        job("job-1", "succeeded", 1),
        job("job-2", "failed", 2),
        job("job-3", "cancelled", 3),
      ]),
    );
    render(<SimulationList projectId="project-1" />);

    await screen.findByText("succeeded");

    expect(screen.queryByRole("button", { name: "■ Cancel" })).toBeNull();
  });

  it("clears_the_job_list_when_the_project_changes", async () => {
    seedPresets({ "job-1": "Alpha" });
    fetchMock
      .mockResolvedValueOnce(page([job("job-1", "succeeded", 1)]))
      .mockImplementationOnce(() => new Promise<Response>(() => {}));
    const { container, rerender } = render(<SimulationList projectId="project-1" />);
    await screen.findByText("Alpha");

    rerender(<SimulationList projectId="project-2" />);

    expect(rowNames(container)).toEqual([]);
  });

  it("picks_up_a_preset_label_written_after_mount", async () => {
    vi.useFakeTimers();
    fetchMock.mockImplementation(() => Promise.resolve(page([job("job-1", "succeeded", 1)])));
    const { container } = render(<SimulationList projectId="project-1" />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    seedPresets({ "job-1": "Alpha" });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });

    expect(rowNames(container)).toEqual(["Alpha"]);
  });

  it("refreshes_once_per_second_and_replaces_the_rows", async () => {
    vi.useFakeTimers();
    seedPresets({ "job-1": "Alpha", "job-2": "Beta" });
    let firstPoll = true;
    fetchMock.mockImplementation(() => {
      const items = firstPoll ? [job("job-1", "succeeded", 1)] : [job("job-2", "failed", 2)];
      firstPoll = false;
      return Promise.resolve(page(items));
    });
    const { container } = render(<SimulationList projectId="project-1" />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });

    expect(rowNames(container)).toEqual(["Beta"]);
  });

  it("stops_refreshing_after_unmount", async () => {
    vi.useFakeTimers();
    fetchMock.mockImplementation(() => Promise.resolve(page([])));
    const { unmount } = render(<SimulationList projectId="project-1" />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(0);
    });
    unmount();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });

    expect(fetchMock.mock.calls.length).toBe(1);
  });

  it("ignores_an_older_in_flight_response", async () => {
    vi.useFakeTimers();
    seedPresets({ "job-1": "Alpha", "job-2": "Beta" });
    let resolveFirst: (response: Response) => void = () => {};
    fetchMock
      .mockImplementationOnce(
        () => new Promise<Response>((resolve) => {
          resolveFirst = resolve;
        }),
      )
      .mockImplementation(() => Promise.resolve(page([job("job-2", "failed", 2)])));
    const { container } = render(<SimulationList projectId="project-1" />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1000);
    });
    await act(async () => {
      resolveFirst(page([job("job-1", "succeeded", 1)]));
    });

    expect(rowNames(container)).toEqual(["Beta"]);
  });
});
