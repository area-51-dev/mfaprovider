import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { fakeApi } from "@/test/fake-api";

import { LinuxPreviewNotice } from "./LinuxPreviewNotice";
import { UpdateNotice } from "./UpdateNotice";

const newer = () => vi.fn().mockResolvedValue({ can_check: true, newer: "9.0.0" });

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
  it("names a newer version and opens the downloads page", async () => {
    const api = start({ checkForUpdate: newer() });
    expect(await screen.findByText("Version 9.0.0 is available.")).toBeInTheDocument();

    await userEvent.click(screen.getByRole("button", { name: "Open downloads" }));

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
