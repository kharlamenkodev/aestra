import { admitJob, ApiError, cancelJob, getJson, streamTicks } from "./api";

export type Preset = {
  id: "move-away" | "perpendicular-crossing";
  label: string;
  description: string;
  tags: string[]; // "link.uma-los.timeline", "20 000 ticks", "10 s"
  configUrl: string; // "/move-away/configuration.json"
  ticksUrl: string; // "/move-away/ticks.jsonl"
};

export const PRESETS_KEY = "sls-ui.presets";

export const MOVE_AWAY: Preset = {
  id: "move-away",
  label: "Move Away",
  description:
    "The UE moves 100 m directly away from the gNodeB along boresight. SNR and path loss decay monotonically with distance.",
  tags: ["link.uma-los.timeline", "20 000 ticks", "10 s"],
  configUrl: "/move-away/configuration.json",
  ticksUrl: "/move-away/ticks.jsonl",
};

export const PERPENDICULAR_CROSSING: Preset = {
  id: "perpendicular-crossing",
  label: "Perpendicular Crossing",
  description:
    "The UE crosses the beam at a fixed range, ±150 m across boresight. SNR traces a parabola peaking at closest approach.",
  tags: ["link.uma-los.timeline", "30 000 ticks", "30 s"],
  configUrl: "/perpendicular-crossing/configuration.json",
  ticksUrl: "/perpendicular-crossing/ticks.jsonl",
};

export function rememberPresetLabel(jobId: string, label: string): void {
  const raw = window.localStorage.getItem(PRESETS_KEY);
  const labels: Record<string, string> = {};
  if (raw !== null) {
    try {
      const parsed: unknown = JSON.parse(raw);
      if (typeof parsed === "object" && parsed !== null && !Array.isArray(parsed)) {
        for (const [id, value] of Object.entries(parsed)) {
          if (typeof value === "string") {
            labels[id] = value;
          }
        }
      }
    } catch {
      // A damaged map starts over; the list tolerates the same.
    }
  }
  labels[jobId] = label;
  window.localStorage.setItem(PRESETS_KEY, JSON.stringify(labels));
}

async function fetchAssetText(url: string): Promise<string> {
  const response = await fetch(url);
  if (!response.ok) {
    throw new ApiError(response.status, "asset_fetch_failed", `failed to fetch ${url}`);
  }
  return response.text();
}

export async function submitPreset(projectId: string, preset: Preset): Promise<string> {
  const configuration: unknown = await getJson(preset.configUrl);
  const jobId = await admitJob(projectId, configuration);
  try {
    const ticks = await fetchAssetText(preset.ticksUrl);
    const count = ticks.trimEnd().split("\n").length;
    await streamTicks(projectId, jobId, ticks, count);
  } catch (cause: unknown) {
    await cancelJob(projectId, jobId).catch(() => undefined);
    throw cause;
  }
  rememberPresetLabel(jobId, preset.label);
  return jobId;
}
