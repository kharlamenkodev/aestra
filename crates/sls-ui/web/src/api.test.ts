import { afterEach, describe, expect, it, vi } from "vitest";
import { ApiError, getJson, postJson } from "./api";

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
});
