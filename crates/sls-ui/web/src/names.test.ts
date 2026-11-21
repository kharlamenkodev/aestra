import { describe, expect, it } from "vitest";
import type { JobSummary } from "./api";
import { deriveLabel, deriveName, formatShort } from "./names";

function jobAt(createdAt: string, scenarioLabel?: string): JobSummary {
  return {
    id: "af064edd-bd94-4249-91ec-77f94747717d",
    state: "queued",
    admission_sequence: 1,
    created_at: createdAt,
    progress: { completed_points: 0, total_points: 30 },
    scenario_label: scenarioLabel,
  };
}

describe("deriveName", () => {
  it("derives_the_scenario_name_with_the_local_start_time", () => {
    const createdAt = new Date(2026, 10, 18, 9, 14).toISOString();

    expect(deriveName(jobAt(createdAt, "Perpendicular Crossing"))).toBe(
      "Perpendicular Crossing — 2026-11-18 09:14",
    );
  });

  it("derives_the_workload_fallback_name_without_a_scenario_label", () => {
    const createdAt = new Date(2026, 10, 18, 9, 14).toISOString();

    expect(deriveName(jobAt(createdAt))).toBe("Timeline — 2026-11-18 09:14");
  });

  it("formats_the_relative_time_line_in_local_time", () => {
    expect(formatShort(new Date(2026, 10, 18, 9, 14).toISOString())).toBe("Nov 18, 09:14");
  });
});

describe("deriveLabel", () => {
  it("returns_the_scenario_label_recorded_on_the_job", () => {
    expect(deriveLabel(jobAt("2026-11-18T09:14:00Z", "Perpendicular Crossing"))).toBe(
      "Perpendicular Crossing",
    );
  });

  it("falls_back_to_timeline_without_a_scenario_label", () => {
    expect(deriveLabel(jobAt("2026-11-18T09:14:00Z"))).toBe("Timeline");
  });
});
