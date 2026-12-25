import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import { fakeApi } from "@/test/fake-api";
import { EXPORT_PASSWORD_NAME, devicePasswordName } from "@/features/credentials/credential-names";

import { ExportScreen } from "./ExportScreen";

function open(overrides: Partial<VaultApi> = {}) {
  const api = fakeApi(overrides);
  const onClose = vi.fn();
  render(
    <ApiContext.Provider value={api}>
      <ExportScreen onClose={onClose} />
    </ApiContext.Provider>,
  );
  return { api, onClose };
}

async function ready() {
  await screen.findByLabelText("Device password");
}

async function fillPasswords(exportPassword = "an export password 123") {
  await userEvent.type(screen.getByLabelText("Device password"), "device pw");
  await userEvent.type(screen.getByLabelText("Export password"), exportPassword);
  await userEvent.type(screen.getByLabelText("Repeat export password"), exportPassword);
}

describe("the export form", () => {
  it("keeps the device password and the export password under their own names", async () => {
    open();
    await ready();
    const device = screen.getByLabelText<HTMLInputElement>("Device password");
    const names = device.form?.querySelectorAll('input[autocomplete="username"]');
    expect(names?.[0]).toHaveValue(devicePasswordName());
    expect(names?.[1]).toHaveValue(EXPORT_PASSWORD_NAME);
    const exportPassword = screen.getByLabelText("Export password");
    expect(exportPassword).toHaveAttribute("name", "export-file-password");
    expect(exportPassword).toHaveAttribute("autocomplete", "new-password");
  });

  it("includes the folders unless asked otherwise", async () => {
    const { api } = open({ exportVault: vi.fn().mockResolvedValue("mfa-provider.mfaexport") });
    await ready();
    const folders = screen.getByRole("checkbox", {
      name: "Include folders, and which account sits in which",
    });
    expect(folders).toBeChecked();
    await userEvent.click(folders);
    await fillPasswords();
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(api.exportVault).toHaveBeenCalledWith("device pw", "an export password 123", false, false);
  });

  it("leaves the sync information out unless asked for, and warns when included", async () => {
    const { api } = open({ exportVault: vi.fn().mockResolvedValue("mfa-provider.mfaexport") });
    await ready();
    const sync = screen.getByRole("checkbox", {
      name: "Include sync information, so the new copy carries on syncing",
    });
    expect(sync).not.toBeChecked();
    expect(screen.queryByText(/keys to your sync files/)).not.toBeInTheDocument();
    await userEvent.click(sync);
    expect(await screen.findByText(/keys to your sync files/)).toBeInTheDocument();
    await fillPasswords();
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(api.exportVault).toHaveBeenCalledWith("device pw", "an export password 123", true, true);
  });

  it("says where the file was saved and warns about it", async () => {
    const { onClose } = open({ exportVault: vi.fn().mockResolvedValue("backup.mfaexport") });
    await ready();
    await fillPasswords();
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByText("Saved as backup.mfaexport.")).toBeInTheDocument();
    expect(screen.getByText(/delete the file when you are done/)).toBeInTheDocument();
    await userEvent.click(screen.getByRole("button", { name: "Done" }));
    expect(onClose).toHaveBeenCalled();
  });

  it("says nothing was written when the dialog was cancelled", async () => {
    open({ exportVault: vi.fn().mockResolvedValue(null) });
    await ready();
    await fillPasswords();
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByText("Export cancelled. Nothing was written.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Done" })).not.toBeInTheDocument();
  });

  it("refuses a password that is too short or not repeated, without calling the core", async () => {
    const { api } = open();
    await ready();
    await userEvent.type(screen.getByLabelText("Device password"), "device pw");
    await userEvent.type(screen.getByLabelText("Export password"), "short");
    await userEvent.type(screen.getByLabelText("Repeat export password"), "short");
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Use at least 8 characters.");
    expect(api.exportVault).not.toHaveBeenCalled();

    await userEvent.clear(screen.getByLabelText("Export password"));
    await userEvent.clear(screen.getByLabelText("Repeat export password"));
    await userEvent.type(screen.getByLabelText("Export password"), "an export password 123");
    await userEvent.type(screen.getByLabelText("Repeat export password"), "another one 12345");
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("The two passwords do not match.");
    expect(api.exportVault).not.toHaveBeenCalled();
  });

  it("keeps the form, forgets a wrong device password, and explains the core's refusals", async () => {
    const { api } = open({
      exportVault: vi
        .fn()
        .mockRejectedValueOnce(new IpcCallError({ code: "wrong_password", message: null }))
        .mockRejectedValueOnce(new IpcCallError({ code: "weak_password", message: null })),
    });
    await ready();
    await fillPasswords();
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Wrong password.");
    expect(screen.getByLabelText<HTMLInputElement>("Device password")).toHaveValue("");

    await userEvent.type(screen.getByLabelText("Device password"), "device pw");
    await userEvent.click(screen.getByRole("button", { name: "Export" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(/too easy to guess/);
    expect(api.exportVault).toHaveBeenCalledTimes(2);
    expect(screen.getByLabelText("Export password")).toBeEnabled();
  });

  it("waits for the passwords before offering the export", async () => {
    open();
    await ready();
    expect(screen.getByRole("button", { name: "Export" })).toBeDisabled();
    await userEvent.type(screen.getByLabelText("Device password"), "device pw");
    expect(screen.getByRole("button", { name: "Export" })).toBeDisabled();
    await userEvent.type(screen.getByLabelText("Export password"), "an export password 123");
    await userEvent.type(screen.getByLabelText("Repeat export password"), "an export password 123");
    expect(screen.getByRole("button", { name: "Export" })).toBeEnabled();
  });
});