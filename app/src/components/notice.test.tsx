import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Notice, type NoticeTone } from "./notice";

describe("Notice", () => {
  it.each<[NoticeTone, string]>([
    ["info", "status"],
    ["success", "status"],
    ["warning", "alert"],
    ["error", "alert"],
  ])("%s is announced as %s", (tone, role) => {
    render(<Notice tone={tone}>Something happened</Notice>);
    const notice = screen.getByRole(role);
    expect(notice).toHaveTextContent("Something happened");
    expect(notice).toHaveAttribute("data-tone", tone);
  });

  it("shows an icon so colour is not the only signal", () => {
    const { container } = render(<Notice tone="error">Broken</Notice>);
    expect(container.querySelector("svg")).toBeInTheDocument();
  });

  it("drops the icon when compact", () => {
    const { container } = render(
      <Notice tone="success" compact>
        Code copied
      </Notice>,
    );
    expect(container.querySelector("svg")).not.toBeInTheDocument();
  });

  it("passes an accessible name through", () => {
    render(
      <Notice tone="info" aria-label="Sync notice">
        Hi
      </Notice>,
    );
    expect(screen.getByRole("status", { name: "Sync notice" })).toBeInTheDocument();
  });
});
