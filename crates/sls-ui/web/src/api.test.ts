import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, getJson, type JobSummary, listAllJobs, postJson } from "./api";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

afterEach(() => {
  fetchMock.mockReset();
});

function problemResponse(): Response {
  return new Response(
    JSON.stringify({
      status: 409,
      code: "project_already_open",
      detail: "another project is already open",
    }),
    {
      status: 409,
      headers: { "Content-Type": "application/problem+json" },
    },
  );
}

describe("api", () => {
  it("parses_a_problem_response_into_an_api_error", async () => {
    fetchMock.mockResolvedValueOnce(problemResponse());

    const failure = getJson("/api/project").catch((error: unknown) => error);

    expect(await failure).toBeInstanceOf(ApiError);
  });

  it("exposes_the_problem_status", async () => {
    fetchMock.mockResolvedValueOnce(problemResponse());

    const failure = getJson("/api/project").catch((error: unknown) => error);

    expect((await failure as ApiError).status).toBe(409);
  });

  it("exposes_the_problem_code", async () => {
    fetchMock.mockResolvedValueOnce(problemResponse());

    const failure = getJson("/api/project").catch((error: unknown) => error);

    expect((await failure as ApiError).code).toBe("project_already_open");
  });

  it("exposes_the_problem_detail", async () => {
    fetchMock.mockResolvedValueOnce(problemResponse());

    const failure = getJson("/api/project").catch((error: unknown) => error);

    expect((await failure as ApiError).detail).toBe("another project is already open");
  });

  it("rethrows_a_network_failure_as_the_original_error", async () => {
    const networkError = new TypeError("fetch failed");
    fetchMock.mockRejectedValueOnce(networkError);

    const failure = postJson("/api/project", { path: "/tmp/x" }).catch(
      (error: unknown) => error,
    );

    expect(await failure).toBe(networkError);
  });

  it("traverses_all_pagination_pages_without_losing_rows", async () => {
    const first: JobSummary = {
      id: "job-1",
      state: "succeeded",
      admission_sequence: 1,
      created_at: "2026-11-18T09:14:00Z",
    };
    const second: JobSummary = {
      id: "job-2",
      state: "running",
      admission_sequence: 2,
      created_at: "2026-11-18T09:15:00Z",
    };
    const third: JobSummary = {
      id: "job-3",
      state: "queued",
      admission_sequence: 3,
      created_at: "2026-11-18T09:16:00Z",
    };
    fetchMock
      .mockResolvedValueOnce(jsonResponse({ items: [first, second], next_cursor: "job-2" }))
      .mockResolvedValueOnce(jsonResponse({ items: [third], next_cursor: null }));

    expect(await listAllJobs("project-1")).toEqual([first, second, third]);
  });

  it("requests_the_next_page_with_the_returned_cursor", async () => {
    const first: JobSummary = {
      id: "job-1",
      state: "succeeded",
      admission_sequence: 1,
      created_at: "2026-11-18T09:14:00Z",
    };
    const second: JobSummary = {
      id: "job-2",
      state: "running",
      admission_sequence: 2,
      created_at: "2026-11-18T09:15:00Z",
    };
    const third: JobSummary = {
      id: "job-3",
      state: "queued",
      admission_sequence: 3,
      created_at: "2026-11-18T09:16:00Z",
    };
    fetchMock.mockImplementation((input: RequestInfo | URL) => {
      const url = typeof input === "string" ? input : input instanceof URL ? input.href : input.url;
      return url.includes("cursor=job-2")
        ? Promise.resolve(jsonResponse({ items: [third], next_cursor: null }))
        : Promise.resolve(jsonResponse({ items: [first, second], next_cursor: "job-2" }));
    });

    expect(
      (await listAllJobs("project-1")).map((job) => job.id),
    ).toEqual(["job-1", "job-2", "job-3"]);
  });

  it("rejects_a_repeated_job_cursor", async () => {
    fetchMock.mockImplementation(() =>
      Promise.resolve(jsonResponse({ items: [], next_cursor: "stuck" }))
    );

    const failure = listAllJobs("project-1").catch((error: unknown) => error);

    expect((await failure as Error).message).toBe("repeated job cursor");
  });
});

function jsonResponse(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
}
