import { describe, expect, it } from "vitest";
import type { ScenarioPreview } from "../api";
import { projectPreview } from "./projectPreview";

const VIEWPORT = { width: 220, height: 120, padding: 16 };

function frame(gnb: [number, number, number], ue: [number, number, number]) {
  return { nodes: { gnb, ue } };
}

describe("projectPreview", () => {
  it("projects_the_move_away_ue_along_strictly_increasing_screen_x", () => {
    const preview: ScenarioPreview = {
      nodes: [{ id: "gnb", kind: "gnb" }, { id: "ue", kind: "ue" }],
      bounds: { x: [0, 200], y: [0, 0] },
      frames: [
        frame([0, 0, 25], [0, 0, 1.5]),
        frame([0, 0, 25], [100, 0, 1.5]),
        frame([0, 0, 25], [200, 0, 1.5]),
      ],
    };

    expect(projectPreview(preview, VIEWPORT)).toEqual({
      frames: [
        {
          nodes: { gnb: { x: 16, y: 60 }, ue: { x: 16, y: 60 } },
          links: [{ from: { x: 16, y: 60 }, to: { x: 16, y: 60 } }],
        },
        {
          nodes: { gnb: { x: 16, y: 60 }, ue: { x: 110, y: 60 } },
          links: [{ from: { x: 16, y: 60 }, to: { x: 110, y: 60 } }],
        },
        {
          nodes: { gnb: { x: 16, y: 60 }, ue: { x: 204, y: 60 } },
          links: [{ from: { x: 16, y: 60 }, to: { x: 204, y: 60 } }],
        },
      ],
      tracks: { ue: [{ x: 16, y: 60 }, { x: 110, y: 60 }, { x: 204, y: 60 }] },
    });
  });

  it("sweeps_the_crossing_ue_across_the_full_plot_height_from_minus_150_to_plus_150", () => {
    const preview: ScenarioPreview = {
      nodes: [{ id: "gnb", kind: "gnb" }, { id: "ue", kind: "ue" }],
      bounds: { x: [50, 50], y: [-150, 150] },
      frames: [
        frame([50, 0, 25], [50, -150, 1.5]),
        frame([50, 0, 25], [50, 0, 1.5]),
        frame([50, 0, 25], [50, 150, 1.5]),
      ],
    };

    const projected = projectPreview(preview, VIEWPORT);

    expect(projected.frames.map((entry) => entry.nodes["ue"]?.y)).toEqual([104, 60, 16]);
  });

  it("links_the_fixed_tower_to_every_ue_of_a_two_ue_frame", () => {
    const preview: ScenarioPreview = {
      nodes: [
        { id: "gnb", kind: "gnb" },
        { id: "ue-1", kind: "ue" },
        { id: "ue-2", kind: "ue" },
      ],
      bounds: { x: [0, 100], y: [0, 100] },
      frames: [
        {
          nodes: {
            gnb: [0, 0, 25],
            "ue-1": [100, 0, 1.5],
            "ue-2": [0, 100, 1.5],
          },
        },
      ],
    };

    expect(projectPreview(preview, VIEWPORT).frames[0]?.links).toEqual([
      { from: { x: 16, y: 104 }, to: { x: 204, y: 104 } },
      { from: { x: 16, y: 104 }, to: { x: 16, y: 16 } },
    ]);
  });
});
