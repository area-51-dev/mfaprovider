import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";
import { fakeApi } from "@/test/fake-api";

import { MergeFolder } from "./MergeFolder";

const folder = (id: string, name: string): FolderView => ({
  id,
  name,
  color: "blue",
  icon: "briefcase",
  icon_image: null,
  account_count: 1,
  sync_target: null,
});

const entry = (id: string, issuer: string, notes: string): EntryView => ({
  id,
  otp_type: "totp",
  issuer,
  account: "me",
  icon: null,
  website: null,
  icon_image: null,
  tags: [],
  notes,
  folder_id: null,
  params: {},
  created_at_ms: 0,
  updated_at_ms: 0,
  code: { state: "ready", text: "482913", period_seconds: 30, seconds_remaining: 12 },
});

function open(
  folders: FolderView[] = [folder("games", "Games"), folder("a", "Work"), folder("b", "work ")],
  opened: FolderView = folder("b", "work "),
) {
  const api = fakeApi({
    listFolders: vi.fn().mockResolvedValue(folders),
    listEntries: vi
      .fn()
      .mockResolvedValue([entry("1", "Old", "first"), entry("2", "New", "second")]),
    previewFolderMerge: vi
      .fn()
      .mockResolvedValue({ accounts_moved: 2, identical: [], similar: [["1", "2"]] }),
  });
  const onDone = vi.fn();
  render(
    <ApiContext.Provider value={api}>
      <MergeFolder folder={opened} onDone={onDone} onCancel={vi.fn()} />
    </ApiContext.Provider>,
  );
  return { api, onDone, user: userEvent.setup() };
}

describe("merging folders", () => {
  it("offers the folder with the same name first and previews it", async () => {
    const { api } = open();
    expect(await screen.findByText(/2 accounts will move into Work/)).toBeInTheDocument();
    expect(api.previewFolderMerge).toHaveBeenCalledWith(["b"], "a");
    expect(api.mergeFolders).not.toHaveBeenCalled();
  });

  it("keeps every look-alike unless one is ticked, and never all of them", async () => {
    const { api, onDone, user } = open();
    await user.click(await screen.findByRole("checkbox", { name: "Delete New · me" }));
    expect(screen.getByRole("checkbox", { name: "Delete Old · me" })).toBeDisabled();

    await user.click(screen.getByRole("button", { name: "Merge folders" }));

    expect(api.mergeFolders).toHaveBeenCalledWith(["b"], "a", ["2"]);
    await waitFor(() => expect(onDone).toHaveBeenCalled());
  });

  it("lists every folder of the name and merges them all into the one that stays", async () => {
    const { api, user } = open(
      [folder("a", "Work"), folder("b", "work "), folder("c", "WORK"), folder("g", "Games")],
      folder("b", "work "),
    );

    await screen.findByRole("heading", { name: /Merge 3 folders named/ });
    expect(screen.getByText(/These 3 folders are called/)).toBeInTheDocument();
    expect(screen.getByText(/Work — 1 account \(stays\)/)).toBeInTheDocument();
    expect(screen.getAllByText(/\(merged in\)/)).toHaveLength(2);
    expect(api.previewFolderMerge).toHaveBeenCalledWith(["b", "c"], "a");

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Merge folders" })).toBeEnabled(),
    );
    await user.click(screen.getByRole("button", { name: "Merge folders" }));
    expect(api.mergeFolders).toHaveBeenCalledWith(["b", "c"], "a", []);
  });

  it("takes the whole group when a folder of another name stays", async () => {
    const { api, user } = open(
      [folder("a", "Work"), folder("b", "work "), folder("g", "Games")],
      folder("b", "work "),
    );

    await screen.findByRole("heading", { name: /Merge 2 folders named/ });
    await user.selectOptions(screen.getByLabelText("Folder that stays"), "g");
    await waitFor(() =>
      expect(api.previewFolderMerge).toHaveBeenLastCalledWith(["b", "a"], "g"),
    );
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Merge folders" })).toBeEnabled(),
    );

    await user.click(screen.getByRole("button", { name: "Merge folders" }));
    expect(api.mergeFolders).toHaveBeenCalledWith(["b", "a"], "g", []);
  });
});
