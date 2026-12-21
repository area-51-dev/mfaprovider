import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import type { HistoryEventView } from "@/ipc/generated/HistoryEventView";
import { fakeApi } from "@/test/fake-api";

import { HistoryScreen } from "./HistoryScreen";

const NOW = Date.now();

const EVENTS: HistoryEventView[] = [
  {
    at_ms: NOW - 2 * 60_000,
    kind: "sync",
    text: "Synced Private",
    lines: ["Came in: 1 account added (Gandi · me)", "To send: 1 folder added (Work)"],
  },
  { at_ms: NOW - 3 * 3_600_000, kind: "account", text: "Added account Gandi · me", lines: [] },
  { at_ms: NOW - 50 * 3_600_000, kind: "folder", text: "Deleted folder Work; its accounts stay", lines: [] },
];

function show(overrides: Partial<VaultApi> = {}, onClose = vi.fn(), since?: number) {
  const api = fakeApi({ history: vi.fn().mockResolvedValue(EVENTS), ...overrides });
  render(
    <ApiContext.Provider value={api}>
      <HistoryScreen onClose={onClose} since={since} />
    </ApiContext.Provider>,
  );
  return { api, onClose, user: userEvent.setup() };
}

describe("the history screen", () => {
  it("lists what happened, in the order the core gives it, with when", async () => {
    show();
    const list = await screen.findByRole("list", { name: "History" });
    const items = within(list).getAllByRole("listitem");
    expect(items).toHaveLength(3);
    expect(items[0]).toHaveTextContent("Synced Private");
    expect(items[0]).toHaveTextContent("2 minutes ago");
    expect(items[1]).toHaveTextContent("Added account Gandi · me");
    expect(items[1]).toHaveTextContent("3 hours ago");
    expect(items[2]).toHaveTextContent("2 days ago");
  });

  it("marks the entries from a given time on, and only those", async () => {
    show({}, vi.fn(), NOW - 4 * 3_600_000);
    const items = await screen.findAllByRole("listitem");
    expect(items.map((item) => item.getAttribute("aria-current"))).toEqual(["true", "true", null]);
  });

  it("marks nothing when no time is given", async () => {
    show();
    const items = await screen.findAllByRole("listitem");
    expect(items.every((item) => !item.hasAttribute("aria-current"))).toBe(true);
  });

  it("shows what a sync brought in and what it had to send", async () => {
    show();
    const first = (await screen.findAllByRole("listitem"))[0];
    expect(first).toHaveTextContent("Came in: 1 account added (Gandi · me)");
    expect(first).toHaveTextContent("To send: 1 folder added (Work)");
  });

  it("says so when nothing has happened yet", async () => {
    show({ history: vi.fn().mockResolvedValue([]) });
    expect(await screen.findByText("Nothing has happened yet.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Clear history" })).not.toBeInTheDocument();
  });

  it("clears the history only after asking, and can be called off", async () => {
    const { api, user } = show({
      history: vi.fn().mockResolvedValueOnce(EVENTS).mockResolvedValue([]),
    });
    await user.click(await screen.findByRole("button", { name: "Clear history" }));
    expect(api.clearHistory).not.toHaveBeenCalled();
    expect(screen.getByText(/names of deleted accounts/i)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Keep it" }));
    expect(api.clearHistory).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Clear history" }));
    await user.click(screen.getByRole("button", { name: "Yes, clear it" }));

    expect(api.clearHistory).toHaveBeenCalledOnce();
    expect(await screen.findByText("Nothing has happened yet.")).toBeInTheDocument();
  });

  it("says when the history cannot be read", async () => {
    show({ history: vi.fn().mockRejectedValue(new IpcCallError({ code: "locked", message: null })) });
    expect(await screen.findByRole("alert")).toBeInTheDocument();
  });

  it("closes with Done", async () => {
    const { user, onClose } = show();
    await user.click(await screen.findByRole("button", { name: "Done" }));
    expect(onClose).toHaveBeenCalledOnce();
  });
});
