import { fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ProjectPicker } from "./ProjectPicker";

const fetchMock = vi.fn<typeof fetch>();

vi.stubGlobal("fetch", fetchMock);

afterEach(() => {
  fetchMock.mockReset();
  window.localStorage.clear();
});

type Entry = { name: string; is_dir: boolean };

function listing(path: string, parent: string | null, entries: Entry[]): Response {
  return new Response(JSON.stringify({ path, parent, entries }), {
    status: 200,
    headers: { "Content-Type": "application/json" },
  });
}

const home: Entry[] = [{ name: "projects", is_dir: true }];
const projects: Entry[] = [
  { name: "radio-study", is_dir: true },
  { name: "notes.txt", is_dir: false },
];
const PROJECTS_PATH = "/home/kharlamenko/projects";

function renderPicker(onOpen: (path: string) => Promise<void>) {
  return render(
    <ProjectPicker
      error={null}
      onOpen={onOpen}
      onPickRecent={() => {}}
      onClose={() => {}}
    />,
  );
}

describe("ProjectPicker", () => {
  it("browses_into_a_subdirectory_and_back_via_the_parent", async () => {
    fetchMock
      .mockResolvedValueOnce(listing("/home/kharlamenko", "/home", home))
      .mockResolvedValueOnce(listing(PROJECTS_PATH, "/home/kharlamenko", projects))
      .mockResolvedValueOnce(listing("/home/kharlamenko", "/home", home));
    renderPicker(async () => {});

    fireEvent.click(await screen.findByText("projects"));
    await screen.findByText("radio-study");
    fireEvent.click(screen.getByText(".."));

    expect((await screen.findByTestId("breadcrumb")).textContent).toBe(
      "homekharlamenko",
    );
  });

  it("updates_the_breadcrumb_when_the_directory_changes", async () => {
    fetchMock
      .mockResolvedValueOnce(listing("/home/kharlamenko", "/home", home))
      .mockResolvedValueOnce(listing(PROJECTS_PATH, "/home/kharlamenko", projects));
    renderPicker(async () => {});

    fireEvent.click(await screen.findByText("projects"));

    expect((await screen.findByTestId("breadcrumb")).textContent).toBe(
      "homekharlamenkoprojects",
    );
  });

  it("renders_files_as_not_selectable", async () => {
    fetchMock.mockResolvedValueOnce(
      listing(PROJECTS_PATH, "/home/kharlamenko", projects),
    );
    renderPicker(async () => {});
    const row = (await screen.findByText("notes.txt")).closest(".browser-row");

    fireEvent.click(screen.getByText("notes.txt"));

    expect({
      dimmed: row?.classList.contains("file"),
      requests: fetchMock.mock.calls.length,
    }).toEqual({ dimmed: true, requests: 1 });
  });

  it("opens_the_selected_directory_as_a_project", async () => {
    const onOpen = vi.fn<(path: string) => Promise<void>>().mockResolvedValue(undefined);
    fetchMock.mockResolvedValueOnce(
      listing(PROJECTS_PATH, "/home/kharlamenko", projects),
    );
    renderPicker(onOpen);

    fireEvent.click(await screen.findByRole("button", { name: "Open projects" }));

    expect(onOpen).toHaveBeenCalledWith(PROJECTS_PATH);
  });

  it("shows_the_api_error_inline_without_crashing", async () => {
    fetchMock.mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          status: 422,
          code: "invalid_path",
          detail: "path must be absolute",
        }),
        { status: 422, headers: { "Content-Type": "application/problem+json" } },
      ),
    );
    renderPicker(async () => {});

    expect(await screen.findByText("path must be absolute")).toBeInTheDocument();
  });
});
