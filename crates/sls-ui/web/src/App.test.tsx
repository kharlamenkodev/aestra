import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

const BOOT_ID = "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d";

function healthyServer(): void {
  fetchMock.mockImplementation((url) => {
    const path = String(url);
    if (path === "/v1/health") {
      return Promise.resolve(
        new Response(JSON.stringify({ status: "ready", server_id: BOOT_ID }), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        }),
      );
    }
    if (path === "/v1/server") {
      return Promise.resolve(
        new Response(JSON.stringify({ server_id: BOOT_ID }), {
          status: 200,
          headers: { "Content-Type": "application/json" },
        }),
      );
    }
    return Promise.reject(new Error(`unmocked request: ${path}`));
  });
}

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
});

describe("App", () => {
  it("renders_the_brand_and_empty_project_state", () => {
    healthyServer();
    const { container } = render(<App />);

    expect({
      brand: container.querySelector(".sidebar .brand")?.textContent,
      emptyState: container.querySelector(".content .empty-state")?.textContent,
    }).toEqual({
      brand: "SSLS UIv0.1",
      emptyState: "Open projectPick a folder on this machine to see its simulations.",
    });
  });

  it("renders_the_brand", () => {
    healthyServer();
    render(<App />);
    expect(screen.getByText("SLS UI")).toBeInTheDocument();
  });

  it("renders_the_empty_project_state", () => {
    healthyServer();
    render(<App />);
    expect(screen.getByRole("heading", { name: "Open project" })).toBeInTheDocument();
  });
});
