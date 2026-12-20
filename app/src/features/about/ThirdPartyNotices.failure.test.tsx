import { render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { ThirdPartyNotices } from "./ThirdPartyNotices";

vi.mock("./third-party-notices.txt?raw", () => {
  throw new Error("chunk failed to load");
});

describe("ThirdPartyNotices when the text cannot be loaded", () => {
  it("says so instead of loading for ever", async () => {
    render(<ThirdPartyNotices />);
    expect(await screen.findByText(/could not be loaded/)).toBeInTheDocument();
  });
});
