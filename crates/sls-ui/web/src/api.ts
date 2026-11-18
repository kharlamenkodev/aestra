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

async function request<T>(path: string, init: RequestInit): Promise<T> {
  const response = await fetch(path, init);
  if (!response.ok) {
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
    throw new ApiError(status, code, detail);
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
