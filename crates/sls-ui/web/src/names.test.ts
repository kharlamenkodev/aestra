import { describe, expect, it } from "vitest";
import type { JobSummary } from "./api";
import { deriveLabel, deriveName, formatShort } from "./names";

function jobAt(createdAt: string): JobSummary {
  return {
    id: "af064edd-bd94-4249-91ec-77f94747717d",
    state: "queued",
    admission_sequence: 1,
    created_at: createdAt,
    progress: { completed_points: 0, total_points: 30 },
  };
}

describe("deriveName", () => {
  it("derives_the_preset_name_with_the_local_start_time", () => {
    const createdAt = new Date(2026, 10, 18, 9, 14).toISOString();
    const presets = new Map([["af064edd-bd94-4249-91ec-77f94747717d", "Perpendicular Crossing"]]);

    expect(deriveName(jobAt(createdAt), presets)).toBe("Perpendicular Crossing — 2026-11-18 09:14");
  });

  it("derives_the_workload_fallback_name_without_a_preset_label", () => {
    const createdAt = new Date(2026, 10, 18, 9, 14).toISOString();

    expect(deriveName(jobAt(createdAt), new Map())).toBe("Timeline — 2026-11-18 09:14");
  });

  it("formats_the_relative_time_line_in_local_time", () => {
    expect(formatShort(new Date(2026, 10, 18, 9, 14).toISOString())).toBe("Nov 18, 09:14");
  });
});

describe("deriveLabel", () => {
  it("returns_the_preset_label_for_a_known_job", () => {
    const presets = new Map([["af064edd-bd94-4249-91ec-77f94747717d", "Perpendicular Crossing"]]);

    expect(deriveLabel(jobAt("2026-11-18T09:14:00Z"), presets)).toBe("Perpendicular Crossing");
  });

  it("falls_back_to_timeline_without_a_preset_label", () => {
    expect(deriveLabel(jobAt("2026-11-18T09:14:00Z"), new Map())).toBe("Timeline");
  });
});
