import { fireEvent, render, screen, within } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Scenario } from "../api";
import { NewSimulationModal } from "./NewSimulationModal";

const MOVE_AWAY_PREVIEW: Scenario["preview"] = {
  nodes: [{ id: "gnb", kind: "gnb" }, { id: "ue", kind: "ue" }],
  bounds: { x: [0, 200], y: [0, 0] },
  frames: [
    { nodes: { gnb: [0, 0, 25], ue: [100, 0, 1.5] } },
    { nodes: { gnb: [0, 0, 25], ue: [150, 0, 1.5] } },
    { nodes: { gnb: [0, 0, 25], ue: [200, 0, 1.5] } },
  ],
};

const CROSSING_PREVIEW: Scenario["preview"] = {
  nodes: [{ id: "gnb", kind: "gnb" }, { id: "ue", kind: "ue" }],
  bounds: { x: [50, 50], y: [-150, 150] },
  frames: [
    { nodes: { gnb: [50, 0, 25], ue: [50, -150, 1.5] } },
    { nodes: { gnb: [50, 0, 25], ue: [50, 0, 1.5] } },
    { nodes: { gnb: [50, 0, 25], ue: [50, 150, 1.5] } },
  ],
};

const TWO_UE_PREVIEW: Scenario["preview"] = {
  nodes: [
    { id: "gnb", kind: "gnb" },
    { id: "ue-1", kind: "ue" },
    { id: "ue-2", kind: "ue" },
  ],
  bounds: { x: [0, 200], y: [0, 100] },
  frames: [
    { nodes: { gnb: [0, 0, 25], "ue-1": [100, 0, 1.5], "ue-2": [150, 100, 1.5] } },
    { nodes: { gnb: [0, 0, 25], "ue-1": [200, 0, 1.5], "ue-2": [150, 100, 1.5] } },
  ],
};

const CATALOG: Scenario[] = [
  {
    id: "move-away",
    label: "Move Away",
    description: "A UE moves away from a fixed gNodeB along the x-axis.",
    tags: ["timeline", "uma-los", "move-away"],
    trajectory: "linear-x",
    tick_count: 20_000,
    ue_count: 1,
    preview: MOVE_AWAY_PREVIEW,
  },
  {
    id: "perpendicular-crossing",
    label: "Perpendicular Crossing",
    description: "A UE crosses the gNodeB boresight perpendicularly.",
    tags: ["timeline", "uma-los", "boresight-crossing"],
    trajectory: "linear-y",
    tick_count: 30_000,
    ue_count: 1,
    preview: CROSSING_PREVIEW,
  },
  {
    id: "two-ue",
    label: "Two UEs",
    description: "One UE moves away while a second UE stays stationary.",
    tags: ["timeline", "uma-los", "multi-ue"],
    trajectory: "linear-x-plus-static",
    tick_count: 20_000,
    ue_count: 2,
    preview: TWO_UE_PREVIEW,
  },
];

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

afterEach(() => {
  fetchMock.mockReset();
});

function jsonResponse(status: number, body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

function serveCatalog(): void {
  fetchMock.mockImplementation((input) => {
    const url = String(input);
    if (url === "/v1/scenarios") {
      return Promise.resolve(jsonResponse(200, CATALOG));
    }
    if (url === "/v1/projects/project-1/scenarios/move-away/jobs") {
      return Promise.resolve(
        jsonResponse(202, { id: "job-1", state: "queued", scenario_label: "Move Away" }),
      );
    }
    return Promise.reject(new Error(`unexpected request: ${url}`));
  });
}

function Harness() {
  const [open, setOpen] = useState(true);
  return open
    ? <NewSimulationModal projectId="project-1" onClose={() => setOpen(false)} />
    : null;
}

function cardText(label: string): (string | null | undefined)[] {
  const card = screen.getByText(label).closest(".pcard");
  return [
    ...(card === null
      ? []
      : Array.from(card.querySelectorAll(".tag"), (node) => node.textContent)),
    card?.querySelector(".preset-desc")?.textContent,
    card?.querySelector(".preset-path")?.textContent,
    card?.querySelector(".start")?.textContent,
  ];
}

function previewSummary(label: string): Record<string, unknown> {
  const card = screen.getByText(label).closest(".pcard") as HTMLElement;
  const previews = card.querySelectorAll(".scenario-preview");
  const preview = previews[0];
  const name = card.querySelector(".preset-name");
  return {
    count: previews.length,
    role: preview?.getAttribute("role"),
    label: preview?.getAttribute("aria-label"),
    aboveName: preview !== undefined && name !== null
      && (preview.compareDocumentPosition(name) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0,
  };
}

describe("NewSimulationModal", () => {
  it("renders_one_labelled_svg_preview_above_the_name_of_every_card", async () => {
    serveCatalog();
    render(<Harness />);

    await screen.findByText("Perpendicular Crossing");

    expect({
      moveAway: previewSummary("Move Away"),
      crossing: previewSummary("Perpendicular Crossing"),
      twoUe: previewSummary("Two UEs"),
    }).toEqual({
      moveAway: {
        count: 1,
        role: "img",
        label: "Scenario preview: Move Away",
        aboveName: true,
      },
      crossing: {
        count: 1,
        role: "img",
        label: "Scenario preview: Perpendicular Crossing",
        aboveName: true,
      },
      twoUe: {
        count: 1,
        role: "img",
        label: "Scenario preview: Two UEs",
        aboveName: true,
      },
    });
  });

  it("lists_one_card_per_served_scenario_with_its_metadata", async () => {
    serveCatalog();
    render(<Harness />);

    await screen.findByText("Perpendicular Crossing");

    expect({
      moveAway: cardText("Move Away"),
      crossing: cardText("Perpendicular Crossing"),
      twoUe: cardText("Two UEs"),
    }).toEqual({
      moveAway: [
        "timeline",
        "uma-los",
        "move-away",
        "20 000 ticks",
        "1 UE",
        "A UE moves away from a fixed gNodeB along the x-axis.",
        "linear-x",
        "Start simulation",
      ],
      crossing: [
        "timeline",
        "uma-los",
        "boresight-crossing",
        "30 000 ticks",
        "1 UE",
        "A UE crosses the gNodeB boresight perpendicularly.",
        "linear-y",
        "Start simulation",
      ],
      twoUe: [
        "timeline",
        "uma-los",
        "multi-ue",
        "20 000 ticks",
        "2 UEs",
        "One UE moves away while a second UE stays stationary.",
        "linear-x-plus-static",
        "Start simulation",
      ],
    });
  });

  it("launches_the_picked_scenario_by_id_with_an_empty_body", async () => {
    serveCatalog();
    render(<Harness />);
    const card = await screen.findByText("Move Away");
    fireEvent.click(
      within(card.closest(".pcard") as HTMLElement).getByRole("button", {
        name: "Start simulation",
      }),
    );

    expect(
      fetchMock.mock.calls.map((call) => [String(call[0]), call[1]?.method, call[1]?.body]),
    ).toEqual([
      ["/v1/scenarios", "GET", undefined],
      ["/v1/projects/project-1/scenarios/move-away/jobs", "POST", "{}"],
    ]);
  });

  it("shows_the_catalog_error_without_rendering_cards", async () => {
    fetchMock.mockImplementation((input) =>
      String(input) === "/v1/scenarios"
        ? Promise.resolve(
          jsonResponse(500, {
            status: 500,
            code: "internal_error",
            detail: "catalog exploded",
          }),
        )
        : Promise.reject(new Error(`unexpected request: ${String(input)}`))
    );
    render(<Harness />);

    expect((await screen.findByText("catalog exploded")).textContent).toBe("catalog exploded");
  });

  it("keeps_the_dialog_open_and_shows_the_error_when_the_launch_fails", async () => {
    fetchMock.mockImplementation((input) => {
      const url = String(input);
      if (url === "/v1/scenarios") {
        return Promise.resolve(jsonResponse(200, CATALOG));
      }
      if (url === "/v1/projects/project-1/scenarios/move-away/jobs") {
        return Promise.resolve(
          jsonResponse(422, {
            status: 422,
            code: "invalid_action",
            detail: "launch exploded",
          }),
        );
      }
      return Promise.reject(new Error(`unexpected request: ${url}`));
    });
    render(<Harness />);
    const card = await screen.findByText("Move Away");
    fireEvent.click(
      within(card.closest(".pcard") as HTMLElement).getByRole("button", {
        name: "Start simulation",
      }),
    );

    expect({
      error: (await screen.findByText("launch exploded")).textContent,
      dialogOpen: screen.queryByText("Move Away") !== null,
    }).toEqual({ error: "launch exploded", dialogOpen: true });
  });

  it("disables_start_while_the_launch_is_in_flight", async () => {
    fetchMock.mockImplementation((input) => {
      const url = String(input);
      if (url === "/v1/scenarios") {
        return Promise.resolve(jsonResponse(200, CATALOG));
      }
      if (url === "/v1/projects/project-1/scenarios/move-away/jobs") {
        return new Promise<Response>(() => {});
      }
      return Promise.reject(new Error(`unexpected request: ${url}`));
    });
    render(<Harness />);
    const card = await screen.findByText("Move Away");
    const start = within(card.closest(".pcard") as HTMLElement).getByRole("button", {
      name: "Start simulation",
    });
    fireEvent.click(start);

    expect(start).toBeDisabled();
  });
});
