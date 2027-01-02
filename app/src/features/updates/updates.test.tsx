import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import { fakeApi } from "@/test/fake-api";

import { LinuxPreviewNotice } from "./LinuxPreviewNotice";
import { UpdateNotice } from "./UpdateNotice";
import { UpdateSection } from "./UpdateSection";

const newer = (download: { file: string; size: number } | null = null) =>
  vi.fn().mockResolvedValue({
    can_check: true,
    from_play: false,
    newer: { version: "9.0.0", notes: "Fixes <b>things</b>", download },
  });

function start(overrides: Partial<VaultApi>) {
  const api = fakeApi(overrides);
  render(
    <ApiContext.Provider value={api}>
      <UpdateNotice />
    </ApiContext.Provider>,
  );
  return api;
}

afterEach(() => {
  window.localStorage.clear();
  vi.restoreAllMocks();
});

describe("the update check at start", () => {
  async function showUpdate() {
    await userEvent.click(await screen.findByRole("button", { name: "Show update" }));
  }

  it("shows the notes as plain text and downloads only after the user agrees", async () => {
    const api = start({ checkForUpdate: newer({ file: "app-setup.exe", size: 3 * 1024 * 1024 }) });
    await showUpdate();
    expect(screen.getByText("Fixes <b>things</b>")).toBeInTheDocument();
    expect(screen.getByRole("dialog")).toHaveTextContent("app-setup.exe (3.0 MB)");
    expect(api.installUpdate).not.toHaveBeenCalled();

    await userEvent.click(screen.getByRole("button", { name: "Download and install" }));

    expect(api.installUpdate).toHaveBeenCalledWith("9.0.0", expect.any(Function));
  });

  it("says why an update failed and lets the user try again", async () => {
    const installUpdate = vi.fn().mockRejectedValue(
      new IpcCallError({
        code: "invalid_input",
        message: "the download failed or its signature is not ours",
      }),
    );
    start({ checkForUpdate: newer({ file: "app.deb", size: 10 }), installUpdate });
    await showUpdate();

    await userEvent.click(screen.getByRole("button", { name: "Download and install" }));

    expect(await screen.findByRole("alert")).toHaveTextContent(/signature is not ours/);
    expect(screen.getByRole("button", { name: "Download and install" })).toBeEnabled();
  });

  it("points at the downloads page where the app cannot update itself", async () => {
    const api = start({ checkForUpdate: newer() });
    await showUpdate();

    await userEvent.click(screen.getByRole("button", { name: "Open downloads page" }));

    expect(api.openReleasesPage).toHaveBeenCalled();
  });

  it("asks nothing when turned off", () => {
    window.localStorage.setItem("mfa-settings", JSON.stringify({ checkForUpdates: false }));
    const api = start({ checkForUpdate: newer() });
    expect(api.checkForUpdate).not.toHaveBeenCalled();
  });

  it("stays silent when the check fails", async () => {
    const api = start({ checkForUpdate: vi.fn().mockRejectedValue(new Error("offline")) });
    await waitFor(() => expect(api.checkForUpdate).toHaveBeenCalled());
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("the Linux preview warning", () => {
  it.each([
    ["Mozilla/5.0 (X11; Linux x86_64)", true],
    ["Mozilla/5.0 (Linux; Android 16)", false],
    ["Mozilla/5.0 (Windows NT 10.0)", false],
  ])("for %s is shown: %s", (agent, shown) => {
    vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue(agent);
    render(<LinuxPreviewNotice />);
    expect(screen.queryByRole("alert") !== null).toBe(shown);
  });
});

describe("the update settings on a phone", () => {
  it.each([
    [true, "Update in Google Play"],
    [false, "Open downloads page"],
  ])("installed from Play: %s, offers %s", async (fromPlay, label) => {
    vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Linux; Android 16)");
    const api = fakeApi({
      checkForUpdate: vi
        .fn()
        .mockResolvedValue({ can_check: false, from_play: fromPlay, newer: null }),
    });
    render(
      <ApiContext.Provider value={api}>
        <UpdateSection checkOnStart onCheckOnStart={() => undefined} />
      </ApiContext.Provider>,
    );
    expect(await screen.findByRole("button", { name: label })).toBeInTheDocument();
  });
});
