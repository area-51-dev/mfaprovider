import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IN_STEP, fakeApi } from "@/test/fake-api";

import { OpenVault } from "./OpenVault";

const targets = [
  { id: "aa", name: "Private", location: "a", is_default: true },
  { id: "bb", name: "Work", location: "b", is_default: false },
];

function open(overrides: Partial<VaultApi>) {
  const api = fakeApi({
    syncStatus: vi.fn().mockResolvedValue({ enabled: true, location: "a", targets, auto: IN_STEP }),
    ...overrides,
  });
  render(
    <ApiContext.Provider value={api}>
      <OpenVault onLock={vi.fn()} theme="system" onThemeChange={vi.fn()} />
    </ApiContext.Provider>,
  );
  return api;
}

const notice = () => screen.queryByRole("status", { name: "Sync notice" });

describe("looking at the sync sources after unlocking", () => {
  it("shows the list at once, even while a source has not answered", async () => {
    open({ syncLook: vi.fn(() => new Promise<boolean>(() => undefined)) });
    expect(await screen.findByRole("button", { name: "Menu" })).toBeInTheDocument();
    expect(notice()).toBeNull();
  });

  it("merges nothing and says nothing when every source is up to date", async () => {
    const api = open({});
    await waitFor(() => expect(api.syncLook).toHaveBeenCalledTimes(2));
    expect(api.syncNow).not.toHaveBeenCalled();
    expect(notice()).toBeNull();
  });

  it("merges what it found and says so until dismissed", async () => {
    const api = open({ syncLook: vi.fn((id: string) => Promise.resolve(id === "bb")) });
    expect(await screen.findByRole("status", { name: "Sync notice" })).toHaveTextContent(
      "Changes from another device arrived.",
    );
    expect(api.syncNow).toHaveBeenCalledOnce();
    await userEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(notice()).toBeNull();
  });

  it("names the source and what came in, and opens the history", async () => {
    const api = open({
      syncLook: vi.fn((id: string) => Promise.resolve(id === "bb")),
      history: vi.fn().mockImplementation(() =>
        Promise.resolve([
          { at_ms: Date.now(), kind: "sync", text: "Synced Work", lines: ["Came in: 2 accounts added"] },
          { at_ms: Date.now(), kind: "sync", text: "Synced Private: nothing new", lines: [] },
          { at_ms: 1, kind: "sync", text: "Synced Old", lines: ["Came in: 9 accounts added"] },
        ]),
      ),
    });
    const found = await screen.findByRole("status", { name: "Sync notice" });
    expect(found).toHaveTextContent("Synced Work: 2 accounts added");
    expect(found).not.toHaveTextContent("Old");
    expect(found).not.toHaveTextContent("Private");
    await userEvent.click(screen.getByRole("button", { name: "See what changed" }));
    expect(api.history).toHaveBeenCalled();
    const list = await screen.findByRole("list", { name: "History" });
    const marked = list.querySelectorAll("[aria-current]");
    expect(marked).toHaveLength(2);
    expect(marked[0]).toHaveTextContent("Synced Work");
  });

  it("still says changes arrived when the history cannot be read", async () => {
    open({
      syncLook: vi.fn((id: string) => Promise.resolve(id === "bb")),
      history: vi.fn().mockRejectedValue(new Error("locked")),
    });
    expect(await screen.findByRole("status", { name: "Sync notice" })).toHaveTextContent(
      "Changes from another device arrived.",
    );
  });

  it("claims nothing arrived when the changed source could not be synced", async () => {
    const api = open({
      syncLook: vi.fn((id: string) => Promise.resolve(id === "bb")),
      syncNow: vi.fn().mockResolvedValue({
        wrote: false,
        local_changed: false,
        older_than_seen: false,
        old_password_returned: false,
        failed: [{ target: "bb", name: "Work", code: "internal" }],
      }),
    });
    await waitFor(() => expect(api.syncNow).toHaveBeenCalled());
    expect(notice()).toBeNull();
  });

  it("treats a source that cannot be reached as nothing to merge", async () => {
    const api = open({ syncLook: vi.fn().mockRejectedValue(new Error("down")) });
    await waitFor(() => expect(api.syncLook).toHaveBeenCalledTimes(2));
    expect(api.syncNow).not.toHaveBeenCalled();
  });
});
