import { render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { App } from "./App";
import { MountedUi, RecentsRecord } from "./testing/mountedUi";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

const BOOT_ID = "3f2a1b8c-12d4-4a5e-9b6c-7d8e9f0ac91d";

function jsonResponse(body: unknown): Response {
  return new Response(JSON.stringify(body), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
}

class ShellText {
  observed(): { brand: string | undefined; emptyState: string | undefined } {
    const recents = new RecentsRecord(null);
    const app = new MountedUi(<App />, (url) => this.serve(url));
    try {
      recents.occupy();
      const container = app.mount();
      try {
        return {
          brand: container.querySelector<HTMLImageElement>(".sidebar .brand-logo")?.alt,
          emptyState: container.querySelector(".content .empty-state")?.textContent,
        };
      } finally {
        app.release();
      }
    } finally {
      recents.release();
    }
  }

  private serve(url: string): Promise<Response> {
    if (url === "/v1/health") {
      return Promise.resolve(jsonResponse({ status: "ready", server_id: BOOT_ID }));
    }
    if (url === "/v1/server") {
      return Promise.resolve(jsonResponse({ server_id: BOOT_ID }));
    }
    return Promise.reject(new Error(`unmocked request: ${url}`));
  }
}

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
    expect(
      new ShellText().observed(),
      "the shell must render the Aestra brand and the open-project empty state",
    ).toEqual({
      brand: "Aestra",
      emptyState: "Open projectPick a folder on this machine to see its jobs.",
    });
  });

  it("renders_the_brand", () => {
    healthyServer();
    render(<App />);
    expect(
      screen.getByRole("img", { name: "Aestra" }).getAttribute("src"),
      "the header logo must resolve to the served Aestra lockup",
    ).toBe("/aestra-logo-dark.svg");
  });

  it("renders_the_empty_project_state", () => {
    healthyServer();
    render(<App />);
    expect(screen.getByRole("heading", { name: "Open project" })).toBeInTheDocument();
  });
});
