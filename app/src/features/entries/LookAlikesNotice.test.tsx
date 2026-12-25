import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import type { LookAlikesView } from "@/ipc/generated/LookAlikesView";

import { LookAlikesNotice } from "./LookAlikesNotice";

const NOW = Date.now();
const HOURS_AGO = (count: number) => NOW - count * 3_600_000;

const DOUBLED: LookAlikesView = {
  folders: [
    [
      { id: "f1", name: "Work", account_count: 3, source: "Private", edited_ms: HOURS_AGO(48) },
      { id: "f2", name: "Work", account_count: 0, source: null, edited_ms: HOURS_AGO(2) },
    ],
  ],
  accounts: [
    [
      { id: "a1", name: "Gandi", folder: "Work", source: "Employer", edited_ms: HOURS_AGO(72), older_copy: true },
      { id: "a2", name: "Gandi", folder: null, source: null, edited_ms: HOURS_AGO(1), older_copy: false },
    ],
  ],
};

/** One pair of accounts that differ in their names, so nothing counts as an older exact copy. */
const RENAMED: LookAlikesView = {
  folders: [],
  accounts: [
    [
      { id: "r1", name: "Gandi", folder: null, source: null, edited_ms: HOURS_AGO(5), older_copy: false },
      { id: "r2", name: "Gandi · work", folder: null, source: null, edited_ms: HOURS_AGO(1), older_copy: false },
    ],
  ],
};

function show(found: LookAlikesView | null) {
  const onDelete = vi.fn();
  const onMerge = vi.fn();
  render(<LookAlikesNotice found={found} onDelete={onDelete} onMerge={onMerge} />);
  return { onDelete, onMerge, user: userEvent.setup() };
}

describe("the look-alike warning", () => {
  it("is closed until opened, and says how many things are doubled", async () => {
    show(DOUBLED);
    const notice = await screen.findByRole("group", { name: "Look-alikes" });
    expect(notice).not.toHaveAttribute("open");
    expect(notice).toHaveTextContent("Some items appear more than once (2)");
  });

  it("lists each folder with its accounts and each account with its folder", async () => {
    const { user } = show(DOUBLED);
    await user.click(await screen.findByText(/Some items appear more than once/));
    const notice = screen.getByRole("group", { name: "Look-alikes" });
    expect(notice).toHaveAttribute("open");
    expect(notice).toHaveTextContent("2 folders are called Work");
    expect(notice).toHaveTextContent("(3 accounts, sync: Private)");
    expect(notice).toHaveTextContent("(0 accounts, this device only)");
    expect(notice).toHaveTextContent("2 accounts hold the same code");
    expect(notice).toHaveTextContent("(in Work, sync: Employer)");
    expect(notice).toHaveTextContent("(in no folder, this device only)");
  });

  it("offers to merge a folder group, and not the account group", async () => {
    const { user, onMerge } = show(DOUBLED);
    await user.click(await screen.findByText(/Some items appear more than once/));
    await user.click(screen.getByRole("button", { name: "Merge these folders…" }));
    expect(onMerge).toHaveBeenCalledExactlyOnceWith("f2");
  });

  it("shows when each double was last edited", async () => {
    const { user } = show(DOUBLED);
    await user.click(await screen.findByText(/Some items appear more than once/));
    const notice = screen.getByRole("group", { name: "Look-alikes" });
    expect(notice).toHaveTextContent("edited 3 days ago");
    expect(notice).toHaveTextContent("edited 1 hour ago");
    expect(notice).toHaveTextContent("edited 2 days ago");
    expect(notice).toHaveTextContent("edited 2 hours ago");
  });

  it("shows nothing when nothing is doubled, and nothing while the lookup is open", () => {
    show({ folders: [], accounts: [] });
    expect(screen.queryByRole("group", { name: "Look-alikes" })).not.toBeInTheDocument();
    show(null);
    expect(screen.queryByRole("group", { name: "Look-alikes" })).not.toBeInTheDocument();
  });

  describe("selecting what to delete", () => {
    async function select(found: LookAlikesView = DOUBLED) {
      const shown = show(found);
      await shown.user.click(await screen.findByText(/Some items appear more than once/));
      return shown;
    }
    const tick = (user: ReturnType<typeof userEvent.setup>, name: RegExp) =>
      user.click(screen.getByRole("checkbox", { name }));

    it("has every box ready and nothing ticked, so nothing can be deleted yet", async () => {
      await select();
      expect(screen.getAllByRole("checkbox")).toHaveLength(4);
      expect(screen.queryAllByRole("checkbox", { checked: true })).toHaveLength(0);
      expect(screen.getByRole("button", { name: "Delete selected (0)" })).toBeDisabled();
    });

    it("counts the ticks and can untick them all", async () => {
      const { user, onDelete } = await select();
      await tick(user, /Gandi \(in no folder/);
      expect(screen.getByRole("button", { name: "Delete selected (1)" })).toBeEnabled();
      await user.click(screen.getByRole("button", { name: "Untick all" }));
      expect(screen.getByRole("button", { name: "Delete selected (0)" })).toBeDisabled();
      expect(onDelete).not.toHaveBeenCalled();
    });

    it("deletes a single double after the one question", async () => {
      const { user, onDelete } = await select();
      await tick(user, /Gandi \(in no folder/);
      await user.click(screen.getByRole("button", { name: "Delete selected (1)" }));
      expect(screen.getByText("Delete 1 thing?")).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Yes, delete 1" }));
      expect(onDelete).toHaveBeenCalledExactlyOnceWith({ accounts: ["a2"], folders: [] });
    });

    it("pre-ticks only the older exact copies and deletes nothing by itself", async () => {
      const { user, onDelete } = await select();
      await user.click(screen.getByRole("button", { name: "Tick the older exact copies" }));
      expect(screen.getByRole("checkbox", { name: /Gandi \(in Work/ })).toBeChecked();
      expect(screen.getByRole("checkbox", { name: /Gandi \(in no folder/ })).not.toBeChecked();
      expect(screen.getAllByRole("checkbox", { checked: true })).toHaveLength(1);
      expect(onDelete).not.toHaveBeenCalled();
    });

    it("has no older exact copies to tick when the names differ", async () => {
      await select(RENAMED);
      expect(screen.getByRole("button", { name: "Tick the older exact copies" })).toBeDisabled();
    });

    it("asks once, naming the count, and then deletes everything ticked", async () => {
      const { user, onDelete } = await select();
      await tick(user, /Gandi \(in Work/);
      await tick(user, /Work \(0 accounts/);
      await user.click(screen.getByRole("button", { name: "Delete selected (2)" }));
      expect(onDelete).not.toHaveBeenCalled();
      expect(screen.getByText("Delete 2 things?")).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Yes, delete 2" }));
      expect(onDelete).toHaveBeenCalledExactlyOnceWith({ accounts: ["a1"], folders: ["f2"] });
      expect(screen.queryAllByRole("checkbox", { checked: true })).toHaveLength(0);
    });

    it("can be called off at the question", async () => {
      const { user, onDelete } = await select();
      await tick(user, /Gandi \(in Work/);
      await user.click(screen.getByRole("button", { name: "Delete selected (1)" }));
      await user.click(screen.getByRole("button", { name: "Keep them" }));
      expect(onDelete).not.toHaveBeenCalled();
      expect(screen.getByRole("checkbox", { name: /Gandi \(in Work/ })).toBeChecked();
    });

    it("warns that you would lose the account when every copy is ticked", async () => {
      const { user, onDelete } = await select();
      await tick(user, /Gandi \(in Work/);
      await tick(user, /Gandi \(in no folder/);
      await user.click(screen.getByRole("button", { name: "Delete selected (2)" }));
      expect(
        screen.getByText(/This removes all 2 accounts that hold this code\. You would lose the account\./),
      ).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: "Yes, delete 2" })).not.toBeInTheDocument();
      expect(onDelete).not.toHaveBeenCalled();
      await user.click(screen.getByRole("button", { name: "Delete all copies" }));
      expect(onDelete).toHaveBeenCalledExactlyOnceWith({ accounts: ["a1", "a2"], folders: [] });
    });

    it("says the accounts stay when every folder of a name is ticked", async () => {
      const { user, onDelete } = await select();
      await tick(user, /Work \(3 accounts/);
      await tick(user, /Work \(0 accounts/);
      await user.click(screen.getByRole("button", { name: "Delete selected (2)" }));
      expect(
        screen.getByText(/This removes all 2 folders called Work\. Their accounts stay, without a folder\./),
      ).toBeInTheDocument();
      await user.click(screen.getByRole("button", { name: "Delete all copies" }));
      expect(onDelete).toHaveBeenCalledExactlyOnceWith({ accounts: [], folders: ["f1", "f2"] });
    });
  });
});
