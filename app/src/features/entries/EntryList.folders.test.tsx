import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import type { EntryView } from "@/ipc/client";
import type { FolderView } from "@/ipc/generated/FolderView";
import { IN_STEP, fakeApi } from "@/test/fake-api";

import { EntryList } from "./EntryList";

function entry(id: string, issuer: string, account: string, folder: string | null): EntryView {
  return {
    id,
    otp_type: "totp",
    issuer,
    account,
    icon: null,
    website: null,
    icon_image: null,
    tags: [],
    notes: "",
    folder_id: folder,
    params: {},
    created_at_ms: 0,
    updated_at_ms: 0,
    code: { state: "ready", text: "482913", period_seconds: 30, seconds_remaining: 12 },
  };
}

const work: FolderView = {
  id: "f1",
  name: "Work",
  color: "blue",
  icon: "briefcase",
  icon_image: null,
  account_count: 2,
  sync_target: null,
};
const fun: FolderView = {
  id: "f2",
  name: "Games",
  color: "red",
  icon: "games",
  icon_image: null,
  account_count: 0,
  sync_target: null,
};

const github = entry("1", "GitHub", "alice", "f1");
const slack = entry("2", "Slack", "alice", "f1");
const bank = entry("3", "Bank", "alice", null);
const orphan = entry("4", "Lost", "alice", "gone");

function open(overrides: Partial<VaultApi> = {}, onEditFolder = vi.fn()) {
  const api = fakeApi({
    listEntries: vi.fn().mockResolvedValue([github, slack, bank, orphan]),
    listFolders: vi.fn().mockResolvedValue([work, fun]),
    ...overrides,
  });
  render(
    <ApiContext.Provider value={api}>
      <EntryList copy={vi.fn()} onEdit={vi.fn()} onEditFolder={onEditFolder} />
    </ApiContext.Provider>,
  );
  return { api, onEditFolder, user: userEvent.setup() };
}

afterEach(() => {
  window.localStorage.clear();
});

describe("the list with folders", () => {
  it("shows the folders first, with their size, then the accounts that are in none", async () => {
    open();
    await screen.findByText("Bank · alice");

    const items = screen.getAllByRole("listitem").map((item) => item.textContent ?? "");
    expect(items[0]).toContain("Work");
    expect(items[0]).toContain("2 accounts");
    expect(items[1]).toContain("Games");
    expect(items[1]).toContain("0 accounts");
    expect(screen.queryByText("GitHub · alice")).not.toBeInTheDocument();
  });

  it("shows a folder's icon image in place of its named icon", async () => {
    open({ listFolders: vi.fn().mockResolvedValue([{ ...work, icon_image: "QUJD" }]) });
    await screen.findByText("Work");
    const card = screen.getByRole("button", { name: "Open folder Work" }).closest("li");
    expect(card?.querySelector('img[src="data:image/png;base64,QUJD"]')).not.toBeNull();
  });

  it("shows an account whose folder is missing as if it had none", async () => {
    open();
    expect(await screen.findByText("Lost · alice")).toBeInTheDocument();
  });

  it("opens a folder to its own accounts and goes back", async () => {
    const { user } = open();

    await user.click(await screen.findByRole("button", { name: "Open folder Work" }));

    expect(await screen.findByText("GitHub · alice")).toBeInTheDocument();
    expect(screen.getByText("Slack · alice")).toBeInTheDocument();
    expect(screen.queryByText("Bank · alice")).not.toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Work" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Back to all accounts" }));
    expect(await screen.findByText("Bank · alice")).toBeInTheDocument();
  });

  it("says what to do in an empty folder", async () => {
    const { user } = open();
    await user.click(await screen.findByRole("button", { name: "Open folder Games" }));
    expect(await screen.findByText(/No accounts in this folder yet/)).toBeInTheDocument();
  });

  it("asks for a new folder and for one to be edited", async () => {
    const { user, onEditFolder } = open();

    await user.click(await screen.findByRole("button", { name: "New folder" }));
    expect(onEditFolder).toHaveBeenLastCalledWith(null);

    await user.click(screen.getByRole("button", { name: "Edit folder Work" }));
    expect(onEditFolder).toHaveBeenLastCalledWith(work);
  });
});

describe("searching folders and what is in them", () => {
  it("finds an account inside a folder, and names the folder", async () => {
    const { user } = open();
    await user.type(await screen.findByLabelText("Search accounts"), "slack");

    const found = await screen.findByText("Slack · alice");
    expect(within(found.closest("li")!).getByText("In Work")).toBeInTheDocument();
    expect(screen.queryByText("Bank · alice")).not.toBeInTheDocument();
  });

  it("finds a folder by its name and the accounts in it", async () => {
    const { user } = open();
    await user.type(await screen.findByLabelText("Search accounts"), "work");

    expect(await screen.findByRole("button", { name: "Open folder Work" })).toBeInTheDocument();
    expect(screen.getByText("GitHub · alice")).toBeInTheDocument();
    expect(screen.getByText("Slack · alice")).toBeInTheDocument();
    expect(screen.queryByText("Bank · alice")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open folder Games" })).not.toBeInTheDocument();
  });

  it("opens a folder found by search and clears the search", async () => {
    const { user } = open();
    await user.type(await screen.findByLabelText("Search accounts"), "games");

    await user.click(await screen.findByRole("button", { name: "Open folder Games" }));

    expect(screen.getByLabelText("Search accounts")).toHaveValue("");
    expect(await screen.findByRole("heading", { name: "Games" })).toBeInTheDocument();
  });

  it("says when nothing matches", async () => {
    const { user } = open();
    await user.type(await screen.findByLabelText("Search accounts"), "zzz");
    expect(await screen.findByText("No account matches.")).toBeInTheDocument();
  });
});

describe("dragging an account", () => {
  function dragTo(grip: HTMLElement, target: Element | null) {
    document.elementFromPoint = vi.fn(() => target);
    fireEvent.pointerDown(grip, { clientX: 5, clientY: 5, pointerId: 1 });
    fireEvent.pointerMove(grip, { clientX: 9, clientY: 9, pointerId: 1 });
    fireEvent.pointerUp(grip, { clientX: 9, clientY: 9, pointerId: 1 });
  }

  it("puts an account into the folder it is dropped on", async () => {
    const { api } = open();
    const grip = await screen.findByRole("button", { name: /^Move Bank · alice/ });
    const folderCard = screen.getByRole("button", { name: "Open folder Games" });

    dragTo(grip, folderCard);

    await waitFor(() => expect(api.putEntryInFolder).toHaveBeenCalledWith("3", "f2"));
  });

  it("takes an account out of the open folder when it is dropped on the header", async () => {
    const { api, user } = open();
    await user.click(await screen.findByRole("button", { name: "Open folder Work" }));
    const grip = await screen.findByRole("button", { name: /^Move GitHub · alice/ });
    const header = screen.getByRole("heading", { name: "Work" }).parentElement;

    dragTo(grip, header);

    await waitFor(() => expect(api.putEntryInFolder).toHaveBeenCalledWith("1", null));
  });

  it("does nothing when dropped on the folder it is already in or on plain space", async () => {
    const { api, user } = open();
    await user.click(await screen.findByRole("button", { name: "Open folder Work" }));
    const grip = await screen.findByRole("button", { name: /^Move GitHub · alice/ });

    dragTo(grip, document.body);

    expect(api.putEntryInFolder).not.toHaveBeenCalled();
  });

  it("offers no grip while searching", async () => {
    const { user } = open();
    await user.type(await screen.findByRole("searchbox", { name: "Search accounts" }), "bank");

    expect(await screen.findByText("Bank · alice")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Drag / })).not.toBeInTheDocument();
  });
});

const choose = (name: string) => userEvent.click(screen.getByRole("menuitem", { name }));

describe("moving accounts without dragging", () => {

  it("moves an account out of its folder from its menu", async () => {
    const { api, user } = open();
    await user.click(await screen.findByRole("button", { name: "Open folder Work" }));
    fireEvent.contextMenu(await screen.findByText("GitHub · alice"));

    await choose("Move out of folder");

    await waitFor(() => expect(api.putEntryInFolder).toHaveBeenCalledWith("1", null));
  });

  it("offers no move-out for an account that is in no folder", async () => {
    open();
    fireEvent.contextMenu(await screen.findByText("Bank · alice"));

    expect(screen.queryByRole("menuitem", { name: "Move out of folder" })).not.toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Select" })).toBeInTheDocument();
  });

  it("selects several accounts and moves them into a folder", async () => {
    const { api, user } = open();
    fireEvent.contextMenu(await screen.findByText("Bank · alice"));
    await choose("Select");
    expect(screen.getByText("1 selected")).toBeInTheDocument();

    await user.click(screen.getByRole("checkbox", { name: "Select Lost · alice" }));
    expect(screen.getByText("2 selected")).toBeInTheDocument();
    await user.selectOptions(screen.getByLabelText("Move selected to"), "f2");

    await waitFor(() => expect(api.putEntryInFolder).toHaveBeenCalledWith("3", "f2"));
    expect(api.putEntryInFolder).toHaveBeenCalledWith("4", "f2");
    expect(await screen.findByText("Moved 2 accounts to Games.")).toBeInTheDocument();
    expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
  });

  it("moves the selected accounts of a folder to no folder, skipping those already there", async () => {
    const { api, user } = open();
    await user.click(await screen.findByRole("button", { name: "Open folder Work" }));
    fireEvent.contextMenu(await screen.findByText("GitHub · alice"));
    await choose("Select");
    await user.click(screen.getByRole("button", { name: "Select all shown" }));
    expect(screen.getByText("2 selected")).toBeInTheDocument();

    await user.selectOptions(screen.getByLabelText("Move selected to"), "No folder");

    await waitFor(() => expect(api.putEntryInFolder).toHaveBeenCalledTimes(2));
    expect(api.putEntryInFolder).toHaveBeenCalledWith("1", null);
    expect(api.putEntryInFolder).toHaveBeenCalledWith("2", null);
  });

  it("keeps the selection and shows the error when a move fails", async () => {
    const putEntryInFolder = vi.fn().mockRejectedValue({ kind: "NotFound" });
    const { user } = open({ putEntryInFolder });
    fireEvent.contextMenu(await screen.findByText("Bank · alice"));
    await choose("Select");

    await user.selectOptions(screen.getByLabelText("Move selected to"), "f2");

    await waitFor(() => expect(putEntryInFolder).toHaveBeenCalledWith("3", "f2"));
    expect(screen.queryByText(/^Moved /)).not.toBeInTheDocument();
    expect(screen.getByRole("toolbar")).toBeInTheDocument();
    expect(screen.getByText("1 selected")).toBeInTheDocument();
    await waitFor(() =>
      expect(document.querySelector('[data-tone="error"]')).toBeInTheDocument(),
    );
  });

  it("ends selection with Cancel and has no move option without a selection", async () => {
    const { user } = open();
    fireEvent.contextMenu(await screen.findByText("Bank · alice"));
    await choose("Select");
    await user.click(screen.getByRole("checkbox", { name: "Select Bank · alice" }));

    expect(screen.getByText("0 selected")).toBeInTheDocument();
    expect(screen.getByLabelText("Move selected to")).toBeDisabled();
    await user.click(screen.getByRole("button", { name: "Cancel" }));
    expect(screen.queryByRole("toolbar")).not.toBeInTheDocument();
  });
});

describe("two cards to a row", () => {
  it("lays cards out in two columns, with the code on its own line, when the setting is on", async () => {
    window.localStorage.setItem("mfa-settings", JSON.stringify({ twoColumns: true }));
    open();
    await screen.findByText("Bank · alice");

    expect(screen.getByRole("list")).toHaveClass("grid-cols-2");
    expect(screen.getByRole("button", { name: "Copy code for Bank · alice" })).toBeInTheDocument();
  });

  it("keeps one card per row by default", async () => {
    open();
    await screen.findByText("Bank · alice");

    expect(screen.getByRole("list")).not.toHaveClass("grid-cols-2");
    expect(screen.getByRole("button", { name: /^Move Bank · alice/ })).toBeInTheDocument();
  });
});

describe("two cards to a row: one size for folders and accounts", () => {
  it.each([true, false])("gives a folder card and an account card the same shape (two columns: %s)", async (twoColumns) => {
    window.localStorage.setItem("mfa-settings", JSON.stringify({ twoColumns }));
    open();
    await screen.findByText("Bank · alice");

    const folderCard = screen.getByRole("button", { name: "Open folder Work" }).closest("li");
    const accountCard = screen.getByText("Bank · alice").closest("li");
    expect(folderCard).toHaveClass("min-h-24", "p-2.5");
    expect(accountCard).toHaveClass("min-h-24", "p-2.5");
    expect(folderCard?.className).toBe(accountCard?.className);
  });

  it("keeps the count on its own line in a compact folder card", async () => {
    window.localStorage.setItem("mfa-settings", JSON.stringify({ twoColumns: true }));
    open();

    expect(await screen.findByText("2 accounts")).toBeInTheDocument();
    expect(screen.getByText("2 accounts").closest("button")).toBeNull();
  });
});

describe("folders and sync targets", () => {
  const targets = (count: number) => ({
    syncStatus: vi.fn().mockResolvedValue({
      enabled: true,
      location: "C:/p",
      auto: IN_STEP,
      targets: [
        { id: "p", name: "Private", location: "C:/p", is_default: true },
        { id: "w", name: "Employer", location: "//w", is_default: false },
      ].slice(0, count),
    }),
  });

  it("names where each folder is kept once there are two or more targets", async () => {
    open({
      ...targets(2),
      listFolders: vi
        .fn()
        .mockResolvedValue([{ ...work, sync_target: "w" }, { ...fun, sync_target: null }]),
    });
    expect(await screen.findByText("Kept in Employer")).toBeInTheDocument();
    expect(screen.getByText("Kept on this device only")).toBeInTheDocument();
  });

  it("says nothing about it with one target or none", async () => {
    open({
      ...targets(1),
      listFolders: vi.fn().mockResolvedValue([{ ...work, sync_target: "p" }]),
    });
    await screen.findByText("Bank · alice");
    expect(screen.queryByText(/Kept/)).not.toBeInTheDocument();
  });
});

describe("reordering folders", () => {
  async function dragFolderOnto(name: string, target: () => Element) {
    const handle = await screen.findByRole("button", { name: `Move folder ${name}` });
    document.elementFromPoint = vi.fn(() => target());
    fireEvent.pointerDown(handle, { clientX: 10, clientY: 200 });
    fireEvent.pointerMove(handle, { clientX: 20, clientY: 220 });
    fireEvent.pointerUp(handle, { clientX: 20, clientY: 220 });
  }
  const card = (name: string) => screen.getByRole("button", { name: `Open folder ${name}` });

  it("gives a folder the place of the folder it is dropped on", async () => {
    const { api } = open();
    await dragFolderOnto("Work", () => card("Games"));
    await waitFor(() => expect(api.moveFolder).toHaveBeenCalledWith("f1", 1));
  });

  it("does nothing when a folder is dropped on itself or on an account", async () => {
    const { api } = open();
    await dragFolderOnto("Work", () => card("Work"));
    await dragFolderOnto("Work", () => screen.getByText(/Bank/));
    expect(api.moveFolder).not.toHaveBeenCalled();
    expect(api.putEntryInFolder).not.toHaveBeenCalled();
  });
});

describe("deleting look-alikes from the warning", () => {
  it("deletes what was ticked, accounts first, and says how many", async () => {
    const edited_ms = 1_700_000_000_000;
    const { api, user } = open({
      lookAlikes: vi.fn().mockResolvedValue({
        accounts: [
          [
            { id: "1", name: "GitHub · alice", folder: "Work", source: null, edited_ms, older_copy: true },
            { id: "3", name: "GitHub · alice", folder: null, source: null, edited_ms, older_copy: false },
          ],
        ],
        folders: [
          [
            { id: "f1", name: "Work", account_count: 2, source: null, edited_ms },
            { id: "f2", name: "Work", account_count: 0, source: null, edited_ms },
          ],
        ],
      }),
    });

    await user.click(await screen.findByText(/Some items appear more than once/));
    await user.click(screen.getByRole("checkbox", { name: /GitHub · alice \(in Work/ }));
    await user.click(screen.getByRole("checkbox", { name: /Work \(0 accounts/ }));
    await user.click(screen.getByRole("button", { name: "Delete selected (2)" }));
    await user.click(screen.getByRole("button", { name: "Yes, delete 2" }));

    await waitFor(() => expect(api.deleteFolder).toHaveBeenCalledWith("f2"));
    expect(api.deleteEntry).toHaveBeenCalledExactlyOnceWith("1");
    expect(await screen.findByText("Deleted 1 account and 1 folder.")).toBeInTheDocument();
  });
});

describe("merging doubled folders from the warning", () => {
  it("opens the merge flow for the folder that is named twice", async () => {
    const edited_ms = 1_700_000_000_000;
    const twin: FolderView = {
      id: "f3",
      name: "Work",
      color: "blue",
      icon: "briefcase",
      icon_image: null,
      account_count: 0,
      sync_target: null,
    };
    const { onEditFolder, user } = open({
      listFolders: vi.fn().mockResolvedValue([work, fun, twin]),
      lookAlikes: vi.fn().mockResolvedValue({
        accounts: [],
        folders: [
          [
            { id: "f1", name: "Work", account_count: 2, source: null, edited_ms },
            { id: "f3", name: "Work", account_count: 0, source: null, edited_ms },
          ],
        ],
      }),
    });

    await user.click(await screen.findByText(/Some items appear more than once/));
    await user.click(screen.getByRole("button", { name: "Merge these folders…" }));

    expect(onEditFolder).toHaveBeenCalledWith(twin, true);
  });
});

describe("marking duplicates on the cards", () => {
  const edited_ms = 1_700_000_000_000;
  /** Bank and Lost share a code; both sit in the root list, so both marks are visible. */
  function openDoubled() {
    return open({
      lookAlikes: vi.fn().mockResolvedValue({
        accounts: [
          [
            { id: "3", name: "Bank · alice", folder: null, source: null, edited_ms, older_copy: true },
            { id: "4", name: "Lost · alice", folder: null, source: null, edited_ms, older_copy: false },
          ],
        ],
        folders: [],
      }),
    });
  }
  const mark = "Show the 2 accounts that hold this code";

  it("marks every card that holds a shared code, and nothing else", async () => {
    openDoubled();

    expect(await screen.findAllByRole("button", { name: mark })).toHaveLength(2);
  });

  it("marks nothing when every code is held once", async () => {
    open();
    await screen.findByText("Bank · alice");

    expect(screen.queryByRole("button", { name: /hold this code/ })).not.toBeInTheDocument();
  });

  it("says so when the doubles lookup fails", async () => {
    open({ lookAlikes: vi.fn().mockRejectedValue(new Error("vault is locked")) });
    await screen.findByText("Bank · alice");

    expect(
      await screen.findByText("Could not check the list for duplicates: vault is locked"),
    ).toBeInTheDocument();
  });

  it("shows the whole group from a mark, and comes back from the banner", async () => {
    const { user } = openDoubled();
    const marks = await screen.findAllByRole("button", { name: mark });
    await user.click(marks[0]);

    expect(
      screen.getByText("Showing 2 accounts that hold the same code."),
    ).toBeInTheDocument();
    expect(screen.getByText("Lost · alice")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Open folder Work" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Show all accounts" }));

    expect(screen.queryByText(/Showing 2 accounts/)).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Open folder Work" })).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: mark })).toHaveLength(2);
  });

  it("leaves the group view when the search starts", async () => {
    const { user } = openDoubled();
    const marks = await screen.findAllByRole("button", { name: mark });
    await user.click(marks[0]);
    await user.type(await screen.findByLabelText("Search accounts"), "github");

    expect(screen.queryByText(/Showing 2 accounts/)).not.toBeInTheDocument();
    expect(await screen.findByText("GitHub · alice")).toBeInTheDocument();
  });
});

describe("a move that changes where an account syncs", () => {
  const leaving = [{ account: "Bank · alice", from: "Private", to: null }];

  async function moveBank() {
    const { api, user } = open({ syncMoves: vi.fn().mockResolvedValue(leaving) });
    fireEvent.contextMenu(await screen.findByText("Bank · alice"));
    await choose("Select");
    await user.selectOptions(screen.getByLabelText("Move selected to"), "f2");
    expect(await screen.findByText(/from sync Private to this device only/)).toBeInTheDocument();
    return { api, user };
  }

  it("is made only after the user agrees", async () => {
    const { api, user } = await moveBank();
    expect(api.putEntryInFolder).not.toHaveBeenCalled();

    await user.click(screen.getByRole("button", { name: "Move" }));

    await waitFor(() => expect(api.putEntryInFolder).toHaveBeenCalledWith("3", "f2"));
  });

  it("is not made when the user cancels, and the selection stays", async () => {
    const { api, user } = await moveBank();

    await user.click(screen.getByRole("button", { name: "Cancel" }));

    expect(api.putEntryInFolder).not.toHaveBeenCalled();
    expect(screen.getByText("1 selected")).toBeInTheDocument();
  });
});

describe("the lookup for doubles", () => {
  it("is not started again by a reload that changed nothing", async () => {
    const { api, user } = open();
    await screen.findByText("Bank · alice");
    await waitFor(() => expect(api.lookAlikes).toHaveBeenCalled());
    const asked = vi.mocked(api.lookAlikes).mock.calls.length;
    const listed = vi.mocked(api.listEntries).mock.calls.length;

    await waitFor(() => expect(vi.mocked(api.listEntries).mock.calls.length).toBeGreaterThan(listed), {
      timeout: 3_000,
    });
    await user.click(document.body);

    expect(api.lookAlikes).toHaveBeenCalledTimes(asked);
  });
});
