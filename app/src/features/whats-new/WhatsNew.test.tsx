import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { WhatsNew } from "./WhatsNew";

const SEEN_KEY = "mfa-whats-new-seen";

function renderWithVersion(version: string) {
  const api = fakeApi({ appVersion: vi.fn().mockResolvedValue(version) });
  render(
    <ApiContext.Provider value={api}>
      <WhatsNew />
    </ApiContext.Provider>,
  );
  return api;
}

beforeEach(() => {
  window.localStorage.clear();
});

describe("the what's-new dialog", () => {
  it("shows the notes of the new version and remembers them once closed", async () => {
    const user = userEvent.setup();
    renderWithVersion("0.14.0");
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "What's new in 0.14.0" })).toBeInTheDocument();
    expect(screen.getAllByRole("listitem").length).toBeGreaterThan(1);
    await user.click(screen.getByRole("button", { name: "Got it" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(SEEN_KEY)).toBe("0.14.0");
  });

  it("stays away when the device already saw this version", async () => {
    window.localStorage.setItem(SEEN_KEY, "0.14.0");
    const api = renderWithVersion("0.14.0");
    await waitFor(() => expect(api.appVersion).toHaveBeenCalled());
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("stays away for a version without notes, and shows again after a newer one arrives", async () => {
    renderWithVersion("9.9.9");
    await waitFor(() => expect(screen.queryAllByRole("dialog")).toHaveLength(0));
    expect(window.localStorage.getItem(SEEN_KEY)).toBeNull();
    renderWithVersion("0.14.0");
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
  });
});