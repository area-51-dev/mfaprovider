import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ApiContext, type VaultApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import { fakeApi } from "@/test/fake-api";

import { DeleteVault } from "./DeleteVault";

const preview = vi.fn().mockResolvedValue({ accounts: 5, only_here: 2, syncs: ["Work"] });

async function ask(overrides: Partial<VaultApi> = {}) {
  const api = fakeApi({ deletePreview: preview, ...overrides });
  const onDeleted = vi.fn();
  render(
    <ApiContext.Provider value={api}>
      <DeleteVault onDeleted={onDeleted} />
    </ApiContext.Provider>,
  );
  await userEvent.click(screen.getByRole("button", { name: "Delete vault…" }));
  return { api, onDeleted };
}

describe("deleting the vault", () => {
  it("says what would be lost and needs the password before anything happens", async () => {
    const { api, onDeleted } = await ask();

    expect(screen.getByRole("alert")).toHaveTextContent("2 of 5 accounts are only on this device");
    expect(screen.getByRole("alert")).toHaveTextContent("To join Work again");
    expect(screen.getByRole("button", { name: "Delete this vault" })).toBeDisabled();

    await userEvent.type(screen.getByLabelText("Device password"), "the password");
    await userEvent.click(screen.getByRole("button", { name: "Delete this vault" }));

    expect(api.deleteVault).toHaveBeenCalledWith("the password");
    expect(onDeleted).toHaveBeenCalled();
  });

  it("stays put when the password is wrong", async () => {
    const deleteVault = vi
      .fn()
      .mockRejectedValue(new IpcCallError({ code: "wrong_password", message: null }));
    const { onDeleted } = await ask({ deleteVault });

    await userEvent.type(screen.getByLabelText("Device password"), "a guess");
    await userEvent.click(screen.getByRole("button", { name: "Delete this vault" }));

    expect(await screen.findByText("Wrong password.")).toBeInTheDocument();
    expect(onDeleted).not.toHaveBeenCalled();
  });
});
