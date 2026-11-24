import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { JobError } from "../api";
import { ErrorCard } from "./ErrorCard";

function contextTexts() {
  return Object.fromEntries(
    ["Scenario", "Tick", "Time (s)", "UE", "Node", "Parameter", "Observed", "Expected"].map(
      (term) => [term, screen.queryByText(term)?.nextSibling?.textContent ?? null],
    ),
  );
}

const LINK_ERROR: JobError = {
  code: "unsupported_link_budget_input",
  message: "scenario two-ue, tick 37, link gnb -> ue_1: propagation failure",
  context: {
    scenario_id: "two-ue",
    tick: 37,
    t_s: 0.0185,
    ue_id: "ue_1",
    node_id: "ue_1",
    parameter: "/links/ue_1/horizontal_distance_m",
    observed: "5",
    expected: "10 <= horizontal distance <= 5000 m",
  },
  cause: { message: "unsupported horizontal_distance_m: observed 5" },
};

describe("ErrorCard", () => {
  it("renders_the_complete_link_context_of_a_scientific_failure", () => {
    render(<ErrorCard error={LINK_ERROR} />);

    expect({
      ...contextTexts(),
      cause: screen.getByText("unsupported horizontal_distance_m: observed 5").textContent,
    }).toEqual({
      Scenario: "two-ue",
      Tick: "37",
      "Time (s)": "0.0185",
      UE: "ue_1",
      Node: "ue_1",
      Parameter: "/links/ue_1/horizontal_distance_m",
      Observed: "5",
      Expected: "10 <= horizontal distance <= 5000 m",
      cause: "unsupported horizontal_distance_m: observed 5",
    });
  });

  it("renders_a_shared_radio_error_without_a_tick", () => {
    render(
      <ErrorCard
        error={{
          code: "invalid_link_budget_input",
          message: "scenario two-ue, shared radio: radio failure",
          context: {
            scenario_id: "two-ue",
            parameter: "/radio/source_temperature_k",
            observed: "0",
            expected: "finite [1, 2000]",
          },
        }}
      />,
    );

    expect(contextTexts()).toEqual({
      Scenario: "two-ue",
      Tick: null,
      "Time (s)": null,
      UE: null,
      Node: null,
      Parameter: "/radio/source_temperature_k",
      Observed: "0",
      Expected: "finite [1, 2000]",
    });
  });

  it("renders_an_error_without_context", () => {
    render(
      <ErrorCard
        error={{ code: "worker_evaluation_failed", message: "tick frame failure" }}
      />,
    );

    expect({
      code: screen.getByText("worker_evaluation_failed").textContent,
      context: contextTexts(),
    }).toEqual({
      code: "worker_evaluation_failed",
      context: {
        Scenario: null,
        Tick: null,
        "Time (s)": null,
        UE: null,
        Node: null,
        Parameter: null,
        Observed: null,
        Expected: null,
      },
    });
  });

  it("renders_arbitrary_node_text_safely_as_text", () => {
    render(
      <ErrorCard
        error={{
          code: "unsupported_link_budget_input",
          message: "scenario s, tick 0, link gnb -> <img src=x>: failure",
          context: {
            scenario_id: "s",
            tick: 0,
            ue_id: "<img src=x>",
            parameter: "/links/<img src=x>/horizontal_distance_m",
            observed: "5",
            expected: "10 <= horizontal distance <= 5000 m",
          },
        }}
      />,
    );

    expect({
      injected: document.querySelector("img"),
      rendered: screen.getByText("<img src=x>").textContent,
    }).toEqual({ injected: null, rendered: "<img src=x>" });
  });
});
