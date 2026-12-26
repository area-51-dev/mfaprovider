import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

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
    expect(screen.getByRole("heading", { name: "0.15.0" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "0.14.0" })).toBeInTheDocument();
    expect(screen.getAllByRole("listitem").length).toBeGreaterThan(2);
    await user.click(screen.getByRole("button", { name: "Got it" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(window.localStorage.getItem(SEEN_KEY)).toBe("0.15.0");
  });

  it("shows only what came after the version the device saw", () => {
    window.localStorage.setItem(SEEN_KEY, "0.14.0");
    render(<WhatsNew />);
    expect(screen.getByRole("dialog")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "0.15.0" })).toBeInTheDocument();
    expect(screen.queryByRole("heading", { name: "0.14.0" })).not.toBeInTheDocument();
  });

  it("stays away when the device saw everything there is", () => {
    window.localStorage.setItem(SEEN_KEY, "0.15.0");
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