import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { NewSimulationModal } from "./NewSimulationModal";

function Harness() {
  const [open, setOpen] = useState(true);
  return open
    ? <NewSimulationModal projectId="project-1" onClose={() => setOpen(false)} />
    : null;
}

function renderModal() {
  return render(<Harness />);
}

function moveAwayCard(): HTMLElement {
  return screen.getByText("Move Away").closest(".pcard") as HTMLElement;
}

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
});

function jsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function textResponse(body: string): Response {
  return new Response(body, {
    status: 200,
    headers: { "Content-Type": "application/x-ndjson" },
  });
}

function problemResponse(status: number, code: string, detail: string): Response {
  return jsonResponse(status, { status, code, detail });
}

function stubHappyPath(overrides: {
  ticksResponse?: () => Promise<Response>;
} = {}): () => Promise<void> {
  let releaseTicks: ((response: Response) => void) | null = null;
  fetchMock.mockImplementation((input) => {
    const url = String(input);
    if (url === "/move-away/configuration.json") {
      return Promise.resolve(jsonResponse(200, { configuration: { nodes: {} } }));
    }
    if (url === "/v1/projects/project-1/jobs/job-1/cancel") {
      return Promise.resolve(jsonResponse(200, { id: "job-1", state: "cancelled" }));
    }
    if (url === "/v1/projects/project-1/jobs") {
      return Promise.resolve(jsonResponse(202, { id: "job-1" }));
    }
    if (url === "/move-away/ticks.jsonl") {
      return Promise.resolve(textResponse("tick-1\ntick-2\ntick-3\n"));
    }
    if (url === "/v1/projects/project-1/jobs/job-1/ticks") {
      return overrides.ticksResponse
        ? overrides.ticksResponse()
        : new Promise<Response>((resolve) => {
          releaseTicks = resolve;
        });
    }
    return Promise.reject(new Error(`unexpected request: ${url}`));
  });
  return async () => {
    await vi.waitUntil(() => releaseTicks !== null);
    await act(async () => {
      releaseTicks?.(jsonResponse(202, { id: "job-1" }));
    });
  };
}

describe("NewSimulationModal", () => {
  it("renders_the_move_away_card_with_its_fixed_metadata", () => {
    renderModal();

    const card = screen.getByText("Move Away").closest(".pcard");
    const text = (selector: string): string | null | undefined =>
      card?.querySelector(selector)?.textContent;
    expect([
      ...(card === null
        ? []
        : Array.from(card.querySelectorAll(".tag"), (node) => node.textContent)),
      text(".preset-desc"),
      text(".preset-path"),
      text(".start"),
      document.querySelector(".preset-foot")?.textContent,
    ]).toEqual([
      "link.uma-los.timeline",
      "20 000 ticks",
      "10 s",
      "The UE moves 100 m directly away from the gNodeB along boresight. SNR and path loss decay monotonically with distance.",
      "UE [100,0,1.5] → [200,0,1.5] · 10 m/s",
      "Start simulation",
      "Both presets run on the shared local server at localhost:8935 — closing the tab never stops a running simulation.",
    ]);
  });

  it("renders_the_perpendicular_crossing_card_with_its_fixed_metadata", () => {
    renderModal();

    const card = screen.getByText("Perpendicular Crossing").closest(".pcard");
    const text = (selector: string): string | null | undefined =>
      card?.querySelector(selector)?.textContent;
    expect([
      ...(card === null
        ? []
        : Array.from(card.querySelectorAll(".tag"), (node) => node.textContent)),
      text(".preset-desc"),
      text(".preset-path"),
      text(".start"),
    ]).toEqual([
      "link.uma-los.timeline",
      "30 000 ticks",
      "30 s",
      "The UE crosses the beam at a fixed range, ±150 m across boresight. SNR traces a parabola peaking at closest approach.",
      "UE [100,−150,1.5] → [100,+150,1.5] · 10 m/s",
      "Start simulation",
    ]);
  });

  it("submits_configuration_then_ticks_in_order", async () => {
    const release = stubHappyPath();
    renderModal();
    fireEvent.click(within(moveAwayCard()).getByRole("button", { name: "Start simulation" }));
    await release();

    const urls = fetchMock.mock.calls.map((call) => String(call[0]));
    expect(urls).toEqual([
      "/move-away/configuration.json",
      "/v1/projects/project-1/jobs",
      "/move-away/ticks.jsonl",
      "/v1/projects/project-1/jobs/job-1/ticks",
    ]);
  });

  it("sends_the_declared_tick_count_header_matching_the_asset_lines", async () => {
    const release = stubHappyPath();
    renderModal();
    fireEvent.click(within(moveAwayCard()).getByRole("button", { name: "Start simulation" }));
    await release();

    const ticksCall = fetchMock.mock.calls.find((call) =>
      String(call[0]).endsWith("/jobs/job-1/ticks")
    );
    const headers = (ticksCall?.[1] as { headers: Record<string, string> }).headers;
    expect(headers["X-Tick-Count"]).toBe("3");
  });

  it("cancels_the_admitted_job_when_the_tick_stream_fails", async () => {
    stubHappyPath({
      ticksResponse: () =>
        Promise.resolve(problemResponse(422, "invalid_configuration", "tick stream exploded")),
    });
    renderModal();
    fireEvent.click(within(moveAwayCard()).getByRole("button", { name: "Start simulation" }));

    await screen.findByText("tick stream exploded");

    const cancelCall = fetchMock.mock.calls.find((call) =>
      String(call[0]).endsWith("/jobs/job-1/cancel")
    );
    const init = cancelCall?.[1] as {
      method: string;
      headers: Record<string, string>;
      body: string;
    };
    expect([init.method, init.headers["Content-Type"], init.body]).toEqual([
      "POST",
      "application/json",
      "{}",
    ]);
  });

  it("skips_the_label_store_when_the_tick_stream_fails", async () => {
    stubHappyPath({
      ticksResponse: () =>
        Promise.resolve(problemResponse(422, "invalid_configuration", "tick stream exploded")),
    });
    renderModal();
    fireEvent.click(within(moveAwayCard()).getByRole("button", { name: "Start simulation" }));

    await screen.findByText("tick stream exploded");

    const stored = window.localStorage.getItem("sls-ui.presets");
    expect(stored === null ? null : JSON.parse(stored)).toBeNull();
  });

  it("stores_the_preset_label_for_the_admitted_job_id", async () => {
    window.localStorage.setItem(
      "sls-ui.presets",
      JSON.stringify({ "job-0": "Perpendicular Crossing" }),
    );
    const release = stubHappyPath();
    renderModal();
    fireEvent.click(within(moveAwayCard()).getByRole("button", { name: "Start simulation" }));
    await release();

    const stored = window.localStorage.getItem("sls-ui.presets");
    expect(stored === null ? null : JSON.parse(stored)).toEqual({
      "job-0": "Perpendicular Crossing",
      "job-1": "Move Away",
    });
  });

  it("disables_start_while_a_submission_is_in_flight", async () => {
    const release = stubHappyPath();
    renderModal();
    const start = within(moveAwayCard()).getByRole("button", { name: "Start simulation" });
    fireEvent.click(start);

    expect(start).toBeDisabled();

    await release();
  });
});
