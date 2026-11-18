import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { App } from "./App";

describe("App", () => {
  it("renders_the_brand_and_empty_project_state", () => {
    const { container } = render(<App />);
    expect(container.querySelector(".shell")).toHaveTextContent(
      "SSLS UIv0.1Open project",
    );
  });

  it("renders_the_brand", () => {
    render(<App />);
    expect(screen.getByText("SLS UI")).toBeInTheDocument();
  });

  it("renders_the_empty_project_state", () => {
    render(<App />);
    expect(screen.getByText("Open project")).toBeInTheDocument();
  });
});
