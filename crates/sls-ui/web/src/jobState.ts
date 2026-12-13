import type { JobState } from "./api";

export const STATE_COLORS: Record<JobState, string> = {
  queued: "#92400e",
  running: "#1d4ed8",
  succeeded: "#166534",
  failed: "#b91c1c",
  cancelled: "#475569",
};
