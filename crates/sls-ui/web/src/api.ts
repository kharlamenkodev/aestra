export class ApiError extends Error {
  constructor(
    readonly status: number,
    readonly code: string,
    readonly detail: string,
  ) {
    super(`${code}: ${detail}`);
    this.name = "ApiError";
  }
}

interface ProblemBody {
  status?: number;
  code?: string;
  detail?: string;
  title?: string;
}

async function apiErrorFrom(response: Response): Promise<ApiError> {
  const status = response.status;
  let code = "unknown_error";
  let detail = `request failed with status ${status}`;
  try {
    const body = (await response.json()) as ProblemBody;
    code = body.code ?? body.title ?? code;
    detail = body.detail ?? detail;
  } catch {
    // The error body was not a parseable problem envelope; keep the defaults.
  }
  return new ApiError(status, code, detail);
}

async function request<T>(path: string, init: RequestInit): Promise<T> {
  const response = await fetch(path, init);
  if (!response.ok) {
    throw await apiErrorFrom(response);
  }
  return (await response.json()) as T;
}

export async function getJson<T>(path: string): Promise<T> {
  return request<T>(path, { method: "GET" });
}

export async function postJson<T>(path: string, body: unknown): Promise<T> {
  return request<T>(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
  });
}

export type Listing = {
  path: string;
  parent: string | null;
  entries: { name: string; is_dir: boolean }[];
};

export type Project = { id: string; root: string; name: string };

type OpenedProject = {
  id: string;
  root: string;
  created_at: string;
};

export function listDirectory(path: string): Promise<Listing> {
  return getJson<Listing>(`/v1/fs?path=${encodeURIComponent(path)}`);
}

function lastSegment(path: string): string {
  const trimmed = path.replace(/\/+$/, "");
  return trimmed.slice(trimmed.lastIndexOf("/") + 1);
}

export async function openProject(root: string): Promise<Project> {
  const opened = await postJson<OpenedProject>("/v1/projects", { root });
  return { id: opened.id, root: opened.root, name: lastSegment(opened.root) };
}

export type ScenarioPreviewNode = {
  id: string;
  kind: string;
};

export type ScenarioPreview = {
  nodes: ScenarioPreviewNode[];
  bounds: { x: [number, number]; y: [number, number] };
  frames: { nodes: Record<string, [number, number, number]> }[];
};

export type Scenario = {
  id: string;
  label: string;
  description: string;
  tags: string[];
  trajectory: string;
  tick_count: number;
  ue_count: number;
  preview: ScenarioPreview;
};

export function listScenarios(): Promise<Scenario[]> {
  return getJson<Scenario[]>("/v1/scenarios");
}

export type JobState = "queued" | "running" | "succeeded" | "failed" | "cancelled";

export type JobProgress = {
  completed_points: number;
  total_points: number;
};

export type JobSummary = {
  id: string;
  state: JobState;
  admission_sequence: number;
  created_at: string;
  started_at?: string;
  finished_at?: string;
  progress?: JobProgress;
  scenario_label?: string;
};

export type JobPage = {
  items: JobSummary[];
  next_cursor: string | null;
};

export type JobErrorContext = {
  scenario_id?: string;
  tick?: number;
  t_s?: number;
  ue_id?: string;
  node_id?: string;
  parameter?: string;
  observed?: string;
  expected?: string;
};

export type JobError = {
  code: string;
  message: string;
  context?: JobErrorContext;
  cause?: { message: string };
};

export type ResolvedConfiguration = {
  kind?: string;
  radio?: { subcarrier_spacing_hz?: number };
  ue_count?: number;
};

export type JobDetail = {
  id: string;
  project_id: string;
  state: JobState;
  admission_sequence: number;
  cancellation_requested: boolean;
  progress: JobProgress;
  created_at: string;
  started_at?: string;
  finished_at?: string;
  configuration: ResolvedConfiguration;
  provenance: unknown;
  error?: JobError;
  record_version: number;
  scenario_id?: string;
  scenario_label?: string;
};

export function jobDetail(projectId: string, jobId: string): Promise<JobDetail> {
  return getJson<JobDetail>(`/v1/projects/${projectId}/jobs/${jobId}`);
}
export function listJobs(projectId: string, cursor?: string): Promise<JobPage> {
  const suffix = cursor === undefined ? "" : `?cursor=${encodeURIComponent(cursor)}`;
  return getJson<JobPage>(`/v1/projects/${projectId}/jobs${suffix}`);
}

export async function listAllJobs(projectId: string): Promise<JobSummary[]> {
  const seen = new Set<string>();
  const jobs: JobSummary[] = [];
  let cursor: string | undefined;
  for (;;) {
    const page = await listJobs(projectId, cursor);
    jobs.push(...page.items);
    const next = page.next_cursor;
    if (next === null) {
      return jobs;
    }
    if (seen.has(next)) {
      throw new Error("repeated job cursor");
    }
    seen.add(next);
    cursor = next;
  }
}

export async function launchScenario(
  projectId: string,
  scenarioId: string,
): Promise<string> {
  const response = await fetch(
    `/v1/projects/${projectId}/scenarios/${scenarioId}/jobs`,
    {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({}),
    },
  );
  if (response.status !== 202) {
    throw await apiErrorFrom(response);
  }
  const snapshot = (await response.json()) as { id?: unknown };
  if (typeof snapshot.id !== "string" || snapshot.id.length === 0) {
    throw new Error("scenario launch response did not include a job id");
  }
  return snapshot.id;
}

export async function cancelJob(projectId: string, jobId: string): Promise<JobSummary> {
  return postJson<JobSummary>(`/v1/projects/${projectId}/jobs/${jobId}/cancel`, {});
}

export type ServerInfo = { server_id: string; port: string };

export async function serverInfo(): Promise<ServerInfo> {
  const body = await getJson<{ server_id?: unknown }>("/v1/server");
  if (typeof body.server_id !== "string" || body.server_id.length === 0) {
    throw new Error("server response did not include a boot id");
  }
  return { server_id: body.server_id, port: window.location.port };
}

export async function shutdownServer(): Promise<void> {
  const response = await fetch("/v1/server/shutdown", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({}),
  });
  if (response.status !== 202) {
    throw await apiErrorFrom(response);
  }
}

export async function health(): Promise<void> {
  const response = await fetch("/v1/health", { method: "GET" });
  if (response.status !== 200) {
    throw await apiErrorFrom(response);
  }
}
