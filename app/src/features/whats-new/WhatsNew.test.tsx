import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { DEFAULT_SETTINGS } from "@/features/settings/settings";

import { WhatsNew } from "./WhatsNew";

const SEEN_KEY = "mfa-whats-new-seen";
const SETTINGS_KEY = "mfa-settings";

function turnNoticesOff() {
  window.localStorage.setItem(
    SETTINGS_KEY,
    JSON.stringify({ ...DEFAULT_SETTINGS, showUpdateNotices: false }),
  );
}

beforeEach(() => {
  window.localStorage.clear();
});

describe("the what's-new dialog", () => {
  it("shows every unseen version newest first and remembers them once closed", async () => {
    const user = userEvent.setup();
    render(<WhatsNew />);
    expect(await screen.findByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "0.19.0" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "0.14.0" })).toBeInTheDocument();
    expect(screen.getAllByRole("listitem").length).toBeGreaterThan(2);
    await user.click(screen.getByRole("button", { name: "Got it" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(SEEN_KEY)).toBe("0.19.0");
  });

  it("shows only what came after the version the device saw", () => {
    window.localStorage.setItem(SEEN_KEY, "0.14.0");
    render(<WhatsNew />);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "0.19.0" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "0.14.0" })).not.toBeInTheDocument();
  });

  it("stays away when the device saw everything there is", () => {
    window.localStorage.setItem(SEEN_KEY, "0.19.0");
    render(<WhatsNew />);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  it("stays away when the settings turn update notices off", () => {
    turnNoticesOff();
    render(<WhatsNew />);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(SEEN_KEY)).toBeNull();
  });
});
describe("the Linux preview warning in the dialog", () => {
  beforeEach(() => {
    vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (X11; Linux x86_64)");
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("is shown even with notices off, and only agreeing closes it for good", async () => {
    turnNoticesOff();
    const user = userEvent.setup();
    const first = render(<WhatsNew />);
    expect(await screen.findByRole("alert")).toHaveTextContent("alpha (pre-release) of Tauri 3");

    await user.keyboard("{Escape}");
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "I understand" }));
    first.unmount();

    render(<WhatsNew />);
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });
});
