import { render } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ScenarioPreview as Preview } from "../api";
import { ScenarioPreview } from "./ScenarioPreview";

const MOVE_AWAY: Preview = {
  nodes: [{ id: "gnb", kind: "gnb" }, { id: "ue", kind: "ue" }],
  bounds: { x: [0, 200], y: [0, 0] },
  frames: [
    { nodes: { gnb: [0, 0, 25], ue: [100, 0, 1.5] } },
    { nodes: { gnb: [0, 0, 25], ue: [150, 0, 1.5] } },
    { nodes: { gnb: [0, 0, 25], ue: [200, 0, 1.5] } },
  ],
};

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("ScenarioPreview", () => {
  it("draws_the_final_frame_statically_under_prefers_reduced_motion", () => {
    vi.stubGlobal("matchMedia", (query: string) => ({
      matches: query === "(prefers-reduced-motion: reduce)",
      media: query,
      addEventListener: () => {},
      removeEventListener: () => {},
    }));

    const { container } = render(<ScenarioPreview label="Move Away" preview={MOVE_AWAY} />);

    expect(
      Array.from(container.querySelectorAll("circle"), (dot) => [
        dot.getAttribute("cx"),
        dot.getAttribute("cy"),
        dot.getAttribute("r"),
      ]),
    ).toEqual([["16", "60", "8"], ["16", "60", "3"], ["204", "60", "6"]]);
  });
});
