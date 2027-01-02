import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError, type IpcErrorCode } from "@/ipc/client";
import { goBack } from "@/lib/back-stack";
import { IN_STEP, fakeApi } from "@/test/fake-api";

import { SECRET_VISIBLE_MS } from "./ShowSyncSecret";
import { SyncScreen } from "./SyncScreen";

const FILE = "C:\\Cloud\\mfa-provider.mfasync";
const PASSPHRASE = "a long sync passphrase";
const SECRET = "ABCD-EFGH-IJKL-MNOP-QRST-UVWX-YZ23";
const TARGET = {
  id: "t1",
  name: "Sync",
  location: FILE,
  is_default: true,
  last_synced_ms: null,
  problem: null,
};
const ON = { enabled: true, location: FILE, targets: [TARGET], auto: IN_STEP };
const OFF = { enabled: false, location: null, targets: [], auto: IN_STEP };

const refusal = (code: IpcErrorCode, message: string | null = null) =>
  new IpcCallError({ code, message });

const outcome = (over: object = {}) => ({
  wrote: false,
  local_changed: false,
  older_than_seen: false,
  old_password_returned: false,
  renamed: null,
  name_clash: null,
  failed: [],
  ...over,
});

type User = ReturnType<typeof userEvent.setup>;

function open(overrides: Partial<VaultApi> = {}) {
  const api = fakeApi({
    chooseSyncFile: vi.fn().mockResolvedValue(FILE),
    syncBeginTurnOn: vi.fn().mockResolvedValue({ sync_secret_text: SECRET, qr_svg: "<svg/>" }),
    ...overrides,
  });
  const user = userEvent.setup();
  const view = render(
    <ApiContext.Provider value={api}>
      <SyncScreen onClose={vi.fn()} />
    </ApiContext.Provider>,
  );
  return { api, user, ...view };
}

const click = async (user: User, name: string | RegExp) =>
  user.click(await screen.findByRole("button", { name }));

/** Opens the "More actions" menu of one sync card and picks an item. */
async function choose(user: User, sync: string, item: string) {
  await click(user, `More actions for ${sync}`);
  await user.click(await screen.findByRole("menuitem", { name: item }));
}

afterEach(() => {
  vi.useRealTimers();
});

describe("turning sync on, on a phone", () => {
  it("also offers an empty file that was made beforehand, for cloud apps that cannot create one", async () => {
    vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Linux; Android 16)");
    const { api, user } = open();
    await click(user, "Turn on sync…");
    await click(user, "Use an empty file I made…");
    expect(api.chooseSyncFile).toHaveBeenCalledWith("open");
    expect(await screen.findByText(FILE)).toBeInTheDocument();
    vi.restoreAllMocks();
  });

  it("does not offer the empty file on a computer, whose dialog can make the file", async () => {
    const { user } = open();
    await click(user, "Turn on sync…");
    expect(screen.queryByRole("button", { name: "Use an empty file I made…" })).not.toBeInTheDocument();
  });
});

describe("turning sync on", () => {
  async function toName(overrides: Partial<VaultApi> = {}) {
    const opened = open(overrides);
    await click(opened.user, "Turn on sync…");
    await click(opened.user, "Choose where to keep the file…");
    return opened;
  }

  async function toPassword(overrides: Partial<VaultApi> = {}) {
    const opened = await toName(overrides);
    await opened.user.type(await screen.findByLabelText("Name of this sync"), "Personal");
    await click(opened.user, "Continue");
    return opened;
  }

  async function choosePassword(user: User, password: string, repeat = password) {
    await user.type(await screen.findByLabelText("Sync password"), password);
    await user.type(screen.getByLabelText("Repeat sync password"), repeat);
    await click(user, "Continue");
  }

  it("warns about the sync file before anything is chosen, as a warning", async () => {
    const { user } = open();
    await click(user, "Turn on sync…");

    const warning = await screen.findByLabelText("About the sync file");
    expect(warning).toHaveTextContent("guesses");
    expect(warning).toHaveTextContent("recovery sheet");
    expect(warning).toHaveTextContent("old copies");
    expect(warning).toHaveClass("border-(--notice-warning)");
  });

  it("chooses a new file, then asks for a password under its own name", async () => {
    const { api } = await toPassword();

    const box = await screen.findByLabelText<HTMLInputElement>("Sync password");

    expect(api.chooseSyncFile).toHaveBeenCalledWith("create");
    expect(api.expectSystemScreen).toHaveBeenCalled();
    expect(screen.getByText(FILE)).toBeInTheDocument();
    expect(box.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync password (Personal)",
    );
  });

  it("stays where it was when the dialog is cancelled", async () => {
    await toName({ chooseSyncFile: vi.fn().mockResolvedValue(null) });

    expect(screen.getByRole("button", { name: "Choose where to keep the file…" })).toBeEnabled();
    expect(screen.queryByLabelText("Sync password")).not.toBeInTheDocument();
  });

  it.each([
    ["too short", "too short", /at least 12/],
    [PASSPHRASE, "another long passphrase", /do not match/],
  ])("does not call the core for %s / %s", async (password, repeat, problem) => {
    const { api, user } = await toPassword();

    await choosePassword(user, password, repeat);

    expect(screen.getByRole("alert")).toHaveTextContent(problem);
    expect(api.syncBeginTurnOn).not.toHaveBeenCalled();
  });

  it("holds the secret in a form of its own, under its own name, for a password manager", async () => {
    const { api, user } = await toPassword();
    await choosePassword(user, PASSPHRASE);

    const box = await screen.findByLabelText<HTMLInputElement>("Sync secret, for your password manager");

    expect(box).toHaveValue(SECRET);
    expect(box).toHaveAttribute("autocomplete", "new-password");
    expect(box.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync secret (Personal)",
    );
    const before = vi.mocked(api.expectSystemScreen).mock.calls.length;

    await click(user, "Save in my password manager");

    expect(api.expectSystemScreen).toHaveBeenCalledTimes(before + 1);
    expect(await screen.findByText(/Sent to your password manager/)).toBeInTheDocument();
    expect(screen.queryByLabelText("Sync secret, for your password manager")).not.toBeInTheDocument();
  });

  it("shows the recovery sheet and turns sync on only once it is saved", async () => {
    const syncStatus = vi.fn().mockResolvedValue(OFF);
    const syncFinishTurnOn = vi.fn(async () => {
      syncStatus.mockResolvedValue(ON);
    });
    const { api, user } = await toPassword({ syncStatus, syncFinishTurnOn });

    await choosePassword(user, PASSPHRASE);

    expect(await screen.findByLabelText("Sync secret")).toHaveTextContent(SECRET);
    expect(screen.getByRole("img", { name: "QR code of the sync secret" })).toBeInTheDocument();
    expect(api.syncBeginTurnOn).toHaveBeenCalledWith("Personal", PASSPHRASE);
    const finish = screen.getByRole("button", { name: "Turn on sync" });
    expect(finish).toBeDisabled();

    await user.click(screen.getByLabelText("I have saved the sync secret"));
    await user.click(finish);

    expect(await screen.findByRole("button", { name: "Sync now" })).toBeInTheDocument();
    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
  });

  it("copies the secret, and says when the clipboard is emptied", async () => {
    const { user } = await toPassword();
    const writeText = vi.fn().mockResolvedValue(undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    await choosePassword(user, PASSPHRASE);

    await click(user, "Copy secret");

    expect(writeText).toHaveBeenCalledWith(SECRET);
    const status = await screen.findByRole("status");
    expect(status).toHaveTextContent("emptied in 30 seconds");
    expect(status).toHaveTextContent(/history .* may keep a copy/);
  });

  it("warns that locking now makes the shown secret useless", async () => {
    const { user } = await toPassword();

    await choosePassword(user, PASSPHRASE);

    expect(await screen.findByText(/locks before you turn sync on/)).toHaveTextContent(
      /new secret/,
    );
  });

  it("keeps the sheet when the file cannot be created", async () => {
    const { user } = await toPassword({
      syncFinishTurnOn: vi.fn().mockRejectedValue(refusal("sync_file_exists")),
    });
    await choosePassword(user, PASSPHRASE);

    await user.click(await screen.findByLabelText("I have saved the sync secret"));
    await click(user, "Turn on sync");

    expect(await screen.findByRole("alert")).toHaveTextContent("already a file there");
    expect(screen.getByLabelText("Sync secret")).toBeInTheDocument();
  });

  it("says why the core refused the password", async () => {
    const { user } = await toPassword({
      syncBeginTurnOn: vi.fn().mockRejectedValue(refusal("weak_password")),
    });

    await choosePassword(user, PASSPHRASE);

    expect(await screen.findByRole("alert")).toHaveTextContent("at least Fair");
  });

  it("drops what is pending when cancelled", async () => {
    const { api, user } = await toPassword();
    await choosePassword(user, PASSPHRASE);

    await click(user, "Cancel");

    expect(api.syncCancel).toHaveBeenCalled();
    expect(await screen.findByRole("button", { name: "Turn on sync…" })).toBeInTheDocument();
  });

  it("goes back to the start of sync, not out of it, on system back", async () => {
    const { api } = await toPassword();
    await screen.findByLabelText("Sync password");

    act(() => void goBack());

    expect(await screen.findByRole("button", { name: "Turn on sync…" })).toBeInTheDocument();
    expect(api.syncCancel).toHaveBeenCalled();
  });

  it("drops what is pending when the screen goes away", async () => {
    const { api, user, unmount } = await toPassword();
    await choosePassword(user, PASSPHRASE);
    await screen.findByLabelText("Sync secret");

    unmount();

    expect(api.syncCancel).toHaveBeenCalled();
  });
});

describe("joining", () => {
  async function toSecret(overrides: Partial<VaultApi> = {}) {
    const opened = open(overrides);
    await click(opened.user, "Turn on sync…");
    await click(opened.user, "Join an existing sync file…");
    await click(opened.user, "Choose the sync file…");
    return opened;
  }

  async function enter(user: User) {
    await user.type(await screen.findByLabelText("Sync secret"), SECRET);
    await click(user, "Continue");
    await user.type(await screen.findByLabelText("Sync password"), PASSPHRASE);
    await click(user, "Open the file");
  }

  it("asks for the secret and the password in separate forms, each named", async () => {
    const { api, user } = await toSecret();

    const secretBox = await screen.findByLabelText<HTMLInputElement>("Sync secret");
    expect(api.chooseSyncFile).toHaveBeenCalledWith("open");
    expect(secretBox).toHaveAttribute("type", "password");
    expect(secretBox.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync secret (Sync)",
    );
    expect(screen.queryByLabelText("Sync password")).not.toBeInTheDocument();

    await user.type(secretBox, SECRET);
    await click(user, "Continue");

    expect(await screen.findByLabelText("Sync password")).toBeInTheDocument();
    expect(screen.queryByLabelText("Sync secret")).not.toBeInTheDocument();
  });

  it("previews what joining does, then joins and runs one round", async () => {
    const calls: string[] = [];
    const syncStatus = vi.fn().mockResolvedValue(OFF);
    const { api, user } = await toSecret({
      syncStatus,
      syncPreviewJoin: vi.fn().mockResolvedValue({ added: 2, duplicates: 1, removed: 0 }),
      syncFinishJoin: vi.fn(async () => {
        calls.push("join");
        syncStatus.mockResolvedValue(ON);
      }),
      syncNow: vi.fn(async () => {
        calls.push("sync");
        return outcome({ wrote: true });
      }),
    });

    await enter(user);

    expect(await screen.findByText("Accounts added to this device: 2")).toBeInTheDocument();
    expect(screen.getByText("Already here and not doubled: 1")).toBeInTheDocument();
    expect(screen.queryByText(/deleted on another device/)).not.toBeInTheDocument();
    expect(api.syncPreviewJoin).toHaveBeenCalledWith(SECRET, PASSPHRASE);
    expect(calls).toEqual([]);

    await click(user, "Join");

    expect(await screen.findByRole("button", { name: "Sync now" })).toBeInTheDocument();
    expect(calls).toEqual(["join", "sync"]);
  });

  it("warns about accounts that joining deletes here", async () => {
    const { user } = await toSecret({
      syncPreviewJoin: vi.fn().mockResolvedValue({ added: 0, duplicates: 0, removed: 3 }),
    });

    await enter(user);

    expect(
      await screen.findByText("Removed here because they were deleted on another device: 3"),
    ).toBeInTheDocument();
  });

  it("shows which file this device sees when the file will not open, to compare with another device", async () => {
    const { api, user } = await toSecret({
      syncPreviewJoin: vi.fn().mockRejectedValue(refusal("sync_cannot_open")),
      syncChosenFingerprint: vi
        .fn()
        .mockResolvedValue({ fingerprint: "9F3A-0C11", size_bytes: 12457, name: "Sync" }),
    });

    await enter(user);

    const seen = await screen.findByLabelText("File seen by this device");
    expect(seen).toHaveTextContent("9F3A-0C11, 12,457 bytes");
    expect(seen).toHaveTextContent("Show file fingerprint");
    expect(api.syncChosenFingerprint).toHaveBeenCalledTimes(2);
  });

  it("says that the name shown on the join screen comes from the file and is not checked yet", async () => {
    await toSecret({
      syncChosenFingerprint: vi
        .fn()
        .mockResolvedValue({ fingerprint: "9F3A-0C11", size_bytes: 12457, name: "Work" }),
    });

    expect(await screen.findByText(/Name written in the file, not checked yet/)).toHaveTextContent(
      "Work",
    );
  });

  it("goes no further, and says so once, when the chosen file cannot be read", async () => {
    await toSecret({
      syncChosenFingerprint: vi.fn().mockRejectedValue(refusal("sync_file_missing")),
    });

    expect(await screen.findAllByRole("alert")).toHaveLength(1);
    expect(screen.queryByLabelText("Sync secret")).not.toBeInTheDocument();
  });

  it("files the password and secret of a file from before names under the plain names", async () => {
    await toSecret({
      syncChosenFingerprint: vi
        .fn()
        .mockResolvedValue({ fingerprint: "AB12-CD34", size_bytes: 1, name: null }),
    });

    const box = await screen.findByLabelText<HTMLInputElement>("Sync secret");

    expect(box.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync secret",
    );
    expect(screen.queryByText(/Name of this sync/)).not.toBeInTheDocument();
  });

  it("offers to scan the secret's QR code when there is a camera", async () => {
    Object.defineProperty(navigator, "mediaDevices", {
      value: { enumerateDevices: vi.fn().mockResolvedValue([{ kind: "videoinput" }]) },
      configurable: true,
    });
    await toSecret();

    expect(await screen.findByRole("button", { name: "Scan its QR code" })).toBeInTheDocument();
  });

  it("lets the secret be typed again after a refusal", async () => {
    const { user } = await toSecret({
      syncPreviewJoin: vi.fn().mockRejectedValue(refusal("sync_cannot_open")),
    });

    await enter(user);

    expect(await screen.findByRole("alert")).toHaveTextContent(/password or sync secret is wrong/);
    await click(user, "Change the sync secret");
    expect(await screen.findByLabelText("Sync secret")).toHaveValue("");
  });
});

describe("sync turned on", () => {
  const on = (overrides: Partial<VaultApi> = {}) =>
    open({ syncStatus: vi.fn().mockResolvedValue(ON), ...overrides });

  it("shows where the file is and that sync runs by itself", async () => {
    on();

    expect(await screen.findByText(FILE)).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: /Sync automatically/ })).toBeChecked();
    expect(screen.getByText(/Last synced at/)).toBeInTheDocument();
  });

  it.each([
    [outcome(), "Already up to date."],
    [outcome({ local_changed: true }), "Changes from the file are now on this device."],
    [outcome({ wrote: true }), "This device's changes are now in the file."],
    [
      outcome({ wrote: true, local_changed: true }),
      "Changes were combined, here and in the file.",
    ],
  ])("says what a round did (%o)", async (result, message) => {
    const { user } = on({ syncNow: vi.fn().mockResolvedValue(result) });

    await click(user, "Sync now");

    expect(await screen.findByText(message)).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });

  it.each([
    ["older_than_seen", /older than one this device has seen/],
    ["old_password_returned", /old sync password opens the file again/],
    ["renamed", /renamed the sync "Sync" to "Work"/],
    ["name_clash", /calls a sync "Work", but a sync on this device already has that name/],
  ])("warns about %s", async (flag, warning) => {
    const value = flag === "renamed" ? { from: "Sync", to: "Work" } : flag === "name_clash" ? "Work" : true;
    const { user } = on({ syncNow: vi.fn().mockResolvedValue(outcome({ [flag]: value })) });

    await click(user, "Sync now");

    expect(await screen.findByRole("alert")).toHaveTextContent(warning);
  });

  it("refuses a name another sync here has, without asking the core, whatever the case", async () => {
    const { api, user } = on();
    await click(user, "Add another sync…");
    await click(user, "Choose where to keep the file…");

    await user.type(await screen.findByLabelText("Name of this sync"), " sync ");
    await click(user, "Continue");

    expect(await screen.findByRole("alert")).toHaveTextContent("already has that name");
    expect(screen.queryByLabelText("Sync password")).not.toBeInTheDocument();
    expect(api.syncBeginTurnOn).not.toHaveBeenCalled();
  });

  it("files each sync's password under its own name", async () => {
    const { user } = on();
    await click(user, "Add another sync…");
    await click(user, "Choose where to keep the file…");
    await user.type(await screen.findByLabelText("Name of this sync"), "Work");
    await click(user, "Continue");

    const box = await screen.findByLabelText<HTMLInputElement>("Sync password");

    expect(box.form?.querySelector('input[autocomplete="username"]')).toHaveValue(
      "mfa-provider sync password (Work)",
    );
  });

  it("asks the core to rename in the file, and says every device takes the name over", async () => {
    const { api, user } = on();
    await choose(user, "Sync", "Rename…");

    expect(await screen.findByText(/written into the sync file/)).toBeInTheDocument();
    await user.clear(screen.getByLabelText("Name of this sync"));
    await user.type(screen.getByLabelText("Name of this sync"), "Home");
    await click(user, "Save name");

    expect(api.syncRename).toHaveBeenCalledWith("t1", "Home");
  });

  it("says another sync here has that name when a rename is refused", async () => {
    const { user } = on({ syncRename: vi.fn().mockRejectedValue(refusal("sync_name_taken")) });
    await choose(user, "Sync", "Rename…");
    await click(user, "Save name");

    expect(await screen.findByRole("alert")).toHaveTextContent("already has that name");
  });

  it("reports a round that failed", async () => {
    const { user } = on({
      syncNow: vi.fn().mockRejectedValue(refusal("sync_file_missing")),
    });

    await click(user, "Sync now");

    expect(await screen.findByRole("alert")).toHaveTextContent("not where it was expected");
  });

  it("shows the sync secret for the device password and hides it again", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const syncRevealSecret = vi
      .fn()
      .mockResolvedValue({ sync_secret_text: SECRET, qr_svg: null });
    const opened = open({ syncStatus: vi.fn().mockResolvedValue(ON), syncRevealSecret });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });

    await choose(user, "Sync", "Show sync secret…");
    expect(opened.api.syncRevealSecret).not.toHaveBeenCalled();
    await user.type(screen.getByLabelText("Device password"), "device pw{enter}");

    expect(await screen.findByLabelText("Sync secret")).toHaveTextContent(SECRET);
    expect(syncRevealSecret).toHaveBeenCalledWith("t1", "device pw");
    act(() => void vi.advanceTimersByTime(SECRET_VISIBLE_MS));
    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
  });

  it("hides the sync secret after a minute although the screen keeps refreshing", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const syncRevealSecret = vi
      .fn()
      .mockResolvedValue({ sync_secret_text: SECRET, qr_svg: null });
    open({ syncStatus: vi.fn().mockImplementation(async () => structuredClone(ON)), syncRevealSecret });
    const user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
    await choose(user, "Sync", "Show sync secret…");
    await user.type(screen.getByLabelText("Device password"), "device pw{enter}");
    await screen.findByLabelText("Sync secret");

    for (let passed = 0; passed < SECRET_VISIBLE_MS; passed += 5_000) {
      await act(() => vi.advanceTimersByTimeAsync(5_000));
    }

    expect(screen.queryByText(SECRET)).not.toBeInTheDocument();
  });

  describe("changing the sync password", () => {
    const NEW_PASSPHRASE = "a brand new sync passphrase";

    async function fillNewPassword(user: User, password = NEW_PASSPHRASE, again = password) {
      await user.type(await screen.findByLabelText("New sync password"), password);
      await user.type(screen.getByLabelText("Repeat new sync password"), again);
      await click(user, "Continue");
    }

    it("needs the new password twice and then the device password, and not the old password", async () => {
      const { api, user } = open({ syncStatus: vi.fn().mockResolvedValue(ON) });

      await choose(user, "Sync", "Change sync password…");
      expect(screen.getByText(/old password is not needed/)).toBeInTheDocument();
      expect(screen.queryByLabelText(/old sync password/i)).not.toBeInTheDocument();
      await fillNewPassword(user);
      expect(api.syncChangePassword).not.toHaveBeenCalled();
      await user.type(screen.getByLabelText("Device password"), "device pw{enter}");

      expect(api.syncChangePassword).toHaveBeenCalledWith("t1", "device pw", NEW_PASSPHRASE);
      expect(await screen.findByRole("status")).toHaveTextContent("The sync password was changed");
    });

    it("refuses a password that is too short or typed differently, before asking for anything", async () => {
      const { api, user } = open({ syncStatus: vi.fn().mockResolvedValue(ON) });

      await choose(user, "Sync", "Change sync password…");
      await fillNewPassword(user, "short", "short");
      expect(await screen.findByRole("alert")).toHaveTextContent("at least");
      await user.clear(screen.getByLabelText("New sync password"));
      await user.clear(screen.getByLabelText("Repeat new sync password"));
      await fillNewPassword(user, NEW_PASSPHRASE, "something else entirely");
      expect(await screen.findByRole("alert")).toHaveTextContent("do not match");
      expect(screen.queryByLabelText("Device password")).not.toBeInTheDocument();
      expect(api.syncChangePassword).not.toHaveBeenCalled();
    });

    it("says why the change was refused and lets the device password be tried again", async () => {
      const syncChangePassword = vi
        .fn()
        .mockRejectedValueOnce(refusal("wrong_password"))
        .mockResolvedValue(outcome({ wrote: true }));
      const { user } = open({ syncStatus: vi.fn().mockResolvedValue(ON), syncChangePassword });

      await choose(user, "Sync", "Change sync password…");
      await fillNewPassword(user);
      await user.type(screen.getByLabelText("Device password"), "wrong{enter}");
      expect(await screen.findByRole("alert")).toBeInTheDocument();

      await user.type(screen.getByLabelText("Device password"), "right{enter}");
      expect(await screen.findByRole("status")).toHaveTextContent("The sync password was changed");
    });

    it("can be given up at either step", async () => {
      const { api, user } = open({ syncStatus: vi.fn().mockResolvedValue(ON) });

      await choose(user, "Sync", "Change sync password…");
      await click(user, "Cancel");
      expect(screen.queryByLabelText("New sync password")).not.toBeInTheDocument();
      await choose(user, "Sync", "Change sync password…");
      await fillNewPassword(user);
      await click(user, "Cancel");
      expect(screen.queryByLabelText("Device password")).not.toBeInTheDocument();
      expect(api.syncChangePassword).not.toHaveBeenCalled();
    });
  });

  describe("the file fingerprint", () => {
    it("is shown for a sync on request, with its size, and nothing else is read before", async () => {
      const syncFileFingerprint = vi
        .fn()
        .mockResolvedValue({ fingerprint: "AB12-CD34", size_bytes: 12457 });
      const { user } = open({ syncStatus: vi.fn().mockResolvedValue(ON), syncFileFingerprint });

      await screen.findByText(FILE);
      expect(syncFileFingerprint).not.toHaveBeenCalled();
      await choose(user, "Sync", "Show file fingerprint");

      expect(await screen.findByLabelText("File fingerprint of Sync")).toHaveTextContent(
        "AB12-CD34, 12,457 bytes",
      );
      expect(syncFileFingerprint).toHaveBeenCalledWith("t1");
    });

    it("says why it cannot be shown when the file is not there", async () => {
      const { user } = open({
        syncStatus: vi.fn().mockResolvedValue(ON),
        syncFileFingerprint: vi.fn().mockRejectedValue(refusal("sync_file_missing")),
      });

      await choose(user, "Sync", "Show file fingerprint");

      expect(await screen.findByRole("alert")).toHaveTextContent("not where it was expected");
      expect(screen.queryByLabelText("File fingerprint of Sync")).not.toBeInTheDocument();
    });
  });

  describe("the more-actions menu", () => {
    it("keeps Sync now in view and holds the other actions in a menu", async () => {
      const { user } = open({ syncStatus: vi.fn().mockResolvedValue(ON) });

      expect(await screen.findByRole("button", { name: "Sync Sync now" })).toBeInTheDocument();
      expect(screen.queryByRole("button", { name: /Rename|Turn off|fingerprint/ })).not.toBeInTheDocument();
      await click(user, "More actions for Sync");

      const items = (await screen.findAllByRole("menuitem")).map((item) => item.textContent);
      expect(items).toEqual([
        "Rename…",
        "Show sync secret…",
        "Change sync password…",
        "Show file fingerprint",
        "Reconnect to file…",
        "Turn off sync…",
      ]);
    });

    it("opens one action at a time", async () => {
      const { user } = open({ syncStatus: vi.fn().mockResolvedValue(ON) });

      await choose(user, "Sync", "Rename…");
      expect(screen.getByLabelText("Name of this sync")).toBeInTheDocument();
      await choose(user, "Sync", "Show sync secret…");

      expect(screen.queryByLabelText("Name of this sync")).not.toBeInTheDocument();
      expect(screen.getByLabelText("Device password")).toBeInTheDocument();
    });
  });

  describe("reconnecting to the file", () => {
    const MISSING = {
      ...TARGET,
      problem: { code: "sync_file_missing", since_ms: 1_700_000_000_000 },
    };
    const NOT_FOUND = { ...ON, targets: [MISSING] };

    it("offers it in a notice when the file is not found", async () => {
      open({ syncStatus: vi.fn().mockResolvedValue(NOT_FOUND) });

      expect(await screen.findByLabelText("File of Sync not found")).toHaveTextContent("pick it again");
      expect(screen.getByRole("button", { name: "Reconnect to file…" })).toBeInTheDocument();
    });

    it("does not offer it in a notice when sync works or fails for another reason", async () => {
      const unreachable = { ...TARGET, problem: { code: "sync_unavailable", since_ms: 1 } };
      open({ syncStatus: vi.fn().mockResolvedValue({ ...ON, targets: [unreachable] }) });

      await screen.findByText(FILE);
      expect(screen.queryByLabelText("File of Sync not found")).not.toBeInTheDocument();
    });

    it("picks the file, asks for the device password, then syncs again", async () => {
      const { api, user } = open({ syncStatus: vi.fn().mockResolvedValue(NOT_FOUND) });

      await click(user, "Reconnect to file…");
      await click(user, "Choose the file…");
      expect(api.chooseSyncFile).toHaveBeenCalledWith("open");
      expect(api.syncReconnect).not.toHaveBeenCalled();
      await user.type(await screen.findByLabelText("Device password"), "device pw{enter}");

      await waitFor(() => expect(api.syncReconnect).toHaveBeenCalledWith("t1", "device pw"));
      expect(api.syncTargetNow).toHaveBeenCalledWith("t1");
      expect(screen.queryByLabelText("Device password")).not.toBeInTheDocument();
    });

    it("says why another file is refused and keeps the form for another try", async () => {
      const syncReconnect = vi.fn().mockRejectedValue(refusal("sync_other_key"));
      const { api, user } = open({
        syncStatus: vi.fn().mockResolvedValue(NOT_FOUND),
        syncReconnect,
      });

      await choose(user, "Sync", "Reconnect to file…");
      await click(user, "Choose the file…");
      await user.type(await screen.findByLabelText("Device password"), "device pw{enter}");

      expect(await screen.findByRole("alert")).toBeInTheDocument();
      expect(api.syncTargetNow).not.toHaveBeenCalled();
      expect(screen.getByLabelText("Device password")).toBeInTheDocument();
    });

    it("can be given up", async () => {
      const { api, user } = open({ syncStatus: vi.fn().mockResolvedValue(NOT_FOUND) });

      await click(user, "Reconnect to file…");
      await click(user, "Cancel");

      expect(api.syncReconnect).not.toHaveBeenCalled();
      expect(screen.queryByRole("button", { name: "Choose the file…" })).not.toBeInTheDocument();
    });
  });

  it("turns sync off only with the device password, saying what stays", async () => {
    const syncStatus = vi.fn().mockResolvedValue(ON);
    const syncTurnOff = vi.fn(async () => {
      syncStatus.mockResolvedValue(OFF);
    });
    const { user } = open({ syncStatus, syncTurnOff });

    await choose(user, "Sync", "Turn off sync…");
    expect(screen.getByLabelText("Keep them on this device only")).toBeChecked();
    expect(screen.getByText(/file is not deleted/)).toBeInTheDocument();
    await user.type(screen.getByLabelText("Device password"), "device pw");
    await click(user, "Turn off");

    expect(await screen.findByRole("button", { name: "Turn on sync…" })).toBeInTheDocument();
    expect(syncTurnOff).toHaveBeenCalledWith("t1", "device pw", true);
  });

  it("can remove the accounts of a target from this device when turning it off", async () => {
    const { api, user } = on();

    await choose(user, "Sync", "Turn off sync…");
    await user.click(screen.getByLabelText("Remove them from this device"));
    await user.type(screen.getByLabelText("Device password"), "device pw");
    await click(user, "Turn off");

    expect(api.syncTurnOff).toHaveBeenCalledWith("t1", "device pw", false);
  });

  it("clears a wrong device password and stays on", async () => {
    const { user } = on({ syncTurnOff: vi.fn().mockRejectedValue(refusal("wrong_password")) });

    await choose(user, "Sync", "Turn off sync…");
    await user.type(screen.getByLabelText("Device password"), "nope{enter}");

    expect(await screen.findByRole("alert")).toHaveTextContent("Wrong password.");
    expect(screen.getByLabelText("Device password")).toHaveValue("");
  });
});

describe("the sync screen", () => {
  it("says so when the status cannot be read", async () => {
    open({ syncStatus: vi.fn().mockRejectedValue(refusal("storage_failed")) });

    expect(await screen.findByRole("alert")).toHaveTextContent("could not be read or written");
  });
});

describe("several sync targets", () => {
  const WORK = {
    id: "t2",
    name: "Employer",
    location: "//work/vault.mfasync",
    is_default: false,
    last_synced_ms: null,
    problem: null,
  };
  const TWO = { enabled: true, location: FILE, targets: [TARGET, WORK], auto: IN_STEP };
  const two = (overrides: Partial<VaultApi> = {}) =>
    open({ syncStatus: vi.fn().mockResolvedValue(TWO), ...overrides });

  it("lists every target with its file, and marks the default", async () => {
    two();

    expect(await screen.findByRole("region", { name: "Sync Employer" })).toHaveTextContent(
      "//work/vault.mfasync",
    );
    expect(screen.getByRole("region", { name: "Sync Sync" })).toHaveTextContent("Default");
    expect(screen.getByRole("region", { name: "Sync Employer" })).not.toHaveTextContent("Default");
  });

  it("syncs only the target whose own button was pressed", async () => {
    const { api, user } = two();

    await click(user, "Sync Employer now");

    expect(api.syncTargetNow).toHaveBeenCalledWith("t2");
    expect(api.syncTargetNow).toHaveBeenCalledTimes(1);
    expect(api.syncNow).not.toHaveBeenCalled();
  });

  it("shows each target's own status: synced, not working, or not yet synced", async () => {
    const synced = { ...TARGET, last_synced_ms: Date.UTC(2026, 11, 6, 12, 5) };
    const broken = {
      id: "t2",
      name: "Employer",
      location: "//work/vault.mfasync",
      is_default: false,
      last_synced_ms: null,
      problem: { code: "storage_failed", since_ms: Date.UTC(2026, 11, 6, 12, 7) },
    };
    open({
      syncStatus: vi.fn().mockResolvedValue({ ...ON, targets: [synced, broken] }),
    });

    expect(await screen.findByLabelText("Status of Sync")).toHaveTextContent("Last synced at");
    expect(screen.getByLabelText("Status of Employer")).toHaveTextContent("Not working since");
  });

  it("says a target has not been synced since unlock", async () => {
    open({ syncStatus: vi.fn().mockResolvedValue(ON) });
    expect(await screen.findByLabelText("Status of Sync")).toHaveTextContent(
      "Not synced since this device was unlocked.",
    );
  });

  it("reloads the status after a target's own sync, which then shows what went wrong", async () => {
    const failing = { ...TARGET, problem: { code: "storage_failed", since_ms: Date.UTC(2026, 11, 6, 12, 7) } };
    const { api, user } = open({
      syncStatus: vi
        .fn()
        .mockResolvedValueOnce(ON)
        .mockResolvedValue({ ...ON, targets: [failing] }),
      syncTargetNow: vi.fn().mockRejectedValue(refusal("storage_failed")),
    });
    await screen.findByText(FILE);

    await click(user, "Sync Sync now");

    expect(await screen.findByLabelText("Status of Sync")).toHaveTextContent("Not working since");
    expect(api.syncStatus).toHaveBeenCalledTimes(2);
  });

  it("acts on the target whose button was pressed", async () => {
    const { api, user } = two();

    await choose(user, "Employer", "Show sync secret…");
    await user.type(screen.getByLabelText("Device password"), "device pw{enter}");

    await screen.findByLabelText("Sync secret");
    expect(api.syncRevealSecret).toHaveBeenCalledWith("t2", "device pw");
  });

  it("makes another target the default", async () => {
    const { api, user } = two();

    await choose(user, "Employer", "Make default");

    expect(api.syncSetDefault).toHaveBeenCalledWith("t2");
  });

  it("explains a cloud app's schedule and opens that app", async () => {
    const { api, user } = open({
      syncStatus: vi
        .fn()
        .mockResolvedValue({ ...ON, targets: [{ ...TARGET, kept_by: "OneDrive" }] }),
    });
    await screen.findByText(FILE);
    expect(screen.getByText(/hands the file to OneDrive/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Open OneDrive" }));
    expect(api.syncOpenKeeper).toHaveBeenCalledWith("t1");
  });

  it("shows no keeper note for a file nobody keeps", async () => {
    open({ syncStatus: vi.fn().mockResolvedValue(ON) });
    await screen.findByText(FILE);
    expect(screen.queryByRole("button", { name: /^Open / })).not.toBeInTheDocument();
  });

  it("offers no choice of default while there is only one target", async () => {
    open({ syncStatus: vi.fn().mockResolvedValue(ON) });
    await screen.findByText(FILE);
    expect(screen.queryByText("Default")).not.toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /the default/ })).not.toBeInTheDocument();
  });

  it("renames a target", async () => {
    const { api, user } = two();

    await choose(user, "Employer", "Rename…");
    const name = screen.getByLabelText("Name of this sync");
    expect(name).toHaveValue("Employer");
    await user.clear(name);
    await user.type(name, "Work");
    await click(user, "Save name");

    expect(api.syncRename).toHaveBeenCalledWith("t2", "Work");
  });

  it("shows why a name was refused", async () => {
    const { user } = two({
      syncRename: vi.fn().mockRejectedValue(refusal("invalid_input", "a sync name is too long")),
    });

    await choose(user, "Employer", "Rename…");
    await click(user, "Save name");

    expect(await screen.findByRole("alert")).toHaveTextContent("too long");
  });

  it("names the targets that could not be synced while the others were", async () => {
    const failed = [{ target: "t2", name: "Employer", code: "sync_file_missing" }];
    const { user } = two({ syncNow: vi.fn().mockResolvedValue(outcome({ wrote: true, failed })) });

    await click(user, "Sync now");

    expect(await screen.findByRole("alert")).toHaveTextContent(
      "Employer could not be synced. The sync file is not where it was expected.",
    );
    expect(screen.getByText("This device's changes are now in the file.")).toBeInTheDocument();
  });

  it("adds another sync file, or joins another, from one place", async () => {
    const { user } = two();

    await click(user, "Add another sync…");
    expect(await screen.findByRole("button", { name: "Choose where to keep the file…" })).toBeEnabled();
    await click(user, "Join an existing sync file…");
    expect(await screen.findByRole("button", { name: "Choose the sync file…" })).toBeEnabled();
  });
});

describe("automatic sync", () => {
  const WITH = (auto: Partial<typeof IN_STEP>) => ({ ...ON, auto: { ...IN_STEP, ...auto } });

  it("turns it off and sets the interval for this device", async () => {
    const { api, user } = open({ syncStatus: vi.fn().mockResolvedValue(ON) });
    await user.click(await screen.findByRole("checkbox", { name: /Sync automatically/ }));
    expect(api.setAutoSync).toHaveBeenCalledWith(false, 5);
    await user.selectOptions(screen.getByLabelText(/Look for changes/), "15");
    expect(api.setAutoSync).toHaveBeenLastCalledWith(true, 15);
  });

  it("says why the device is not in step, and when sync last worked", async () => {
    open({
      syncStatus: vi.fn().mockResolvedValue(
        WITH({
          in_step: false,
          needs_attention: true,
          problem: { code: "sync_file_missing", since_ms: 1_700_000_000_000 },
        }),
      ),
    });
    expect(await screen.findByText(/Sync has not worked since/)).toBeInTheDocument();
    expect(screen.getByText(/not where it was expected/)).toBeInTheDocument();
  });

  it("says it is off, and that Sync now is then needed", async () => {
    open({
      syncStatus: vi.fn().mockResolvedValue(WITH({ enabled: false, needs_attention: true })),
    });
    expect(await screen.findByText(/Automatic sync is off on this device/)).toBeInTheDocument();
    expect(screen.getByLabelText(/Look for changes/)).toBeDisabled();
  });

  it("keeps a warning until the user has seen it", async () => {
    const { api, user } = open({
      syncStatus: vi.fn().mockResolvedValue(WITH({ older_than_seen: true })),
    });
    expect(await screen.findByText(/older than one this device has seen/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "I have seen this" }));
    expect(api.syncWarningsSeen).toHaveBeenCalled();
  });

  it("is looked at again every few seconds", async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const syncStatus = vi.fn().mockResolvedValue(ON);
    open({ syncStatus });
    await screen.findByText(FILE);
    const calls = syncStatus.mock.calls.length;
    await act(() => vi.advanceTimersByTimeAsync(6_000));
    expect(syncStatus.mock.calls.length).toBeGreaterThan(calls);
    vi.useRealTimers();
  });
});
