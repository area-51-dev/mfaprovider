import { useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { PasswordStrengthMeter } from "@/components/PasswordStrengthMeter";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { Notice } from "@/components/notice";
import { CredentialName } from "@/features/credentials/CredentialName";
import { EXPORT_PASSWORD_NAME, devicePasswordName } from "@/features/credentials/credential-names";
import { newPasswordProblem } from "@/features/session/password-rules";
import { useApi } from "@/ipc/api-context";
import { IpcCallError } from "@/ipc/client";
import { describeError } from "@/ipc/error-message";

/**
 * Writes the vault to an export file the person chooses where to put (ADR-0052): the device
 * password is asked again, and the file is sealed with a password of its own.
 */
export function ExportScreen({ onClose }: { onClose: () => void }) {
  const api = useApi();
  const [devicePassword, setDevicePassword] = useState("");
  const [password, setPassword] = useState("");
  const [confirmation, setConfirmation] = useState("");
  const [folders, setFolders] = useState(true);
  const [sync, setSync] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [saved, setSaved] = useState<string | null>(null);
  const [cancelled, setCancelled] = useState(false);

  async function submit(event: FormEvent) {
    event.preventDefault();
    const found = newPasswordProblem(password, confirmation);
    setProblem(found);
    if (found) {
      return;
    }
    setBusy(true);
    setCancelled(false);
    try {
      const name = await api.exportVault(devicePassword, password, folders, sync);
      if (name === null) {
        setCancelled(true);
      } else {
        setSaved(name);
      }
    } catch (error) {
      if (error instanceof IpcCallError && error.code === "wrong_password") {
        setDevicePassword("");
      }
      setProblem(describeError(error));
    } finally {
      setBusy(false);
    }
  }

  if (saved !== null) {
    return (
      <section aria-label="Export finished" className="flex flex-col gap-4">
        <h2 className="text-lg font-semibold">Export finished</h2>
        <Notice tone="success">Saved as {saved}.</Notice>
        <Notice tone="warning">
          The file holds your secret keys, sealed with the export password.
          {sync ? " It also holds the keys to your sync files." : ""} Anyone with the file and
          that password can read your accounts: keep both safe, and delete the file when you are
          done with it.
        </Notice>
        <Button className="self-start" onClick={onClose}>
          Done
        </Button>
      </section>
    );
  }

  return (
    <section aria-label="Export" className="flex flex-col gap-4">
      <h2 className="text-lg font-semibold">Export accounts</h2>
      <p className="text-sm text-muted-foreground">
        The export file holds your accounts{folders ? " and their folders" : ""}, sealed with a
        password of its own — not your device password. It moves your vault to another copy of the
        app or serves as a backup.
      </p>
      <form className="flex flex-col gap-3" onSubmit={(event) => void submit(event)}>
        <CredentialName name={devicePasswordName()} />
        <div className="flex flex-col gap-2">
          <Label htmlFor="device-password">Device password</Label>
          <PasswordInput
            id="device-password"
            name="device-password"
            autoComplete="current-password"
            value={devicePassword}
            onChange={(event) => setDevicePassword(event.target.value)}
            disabled={busy}
          />
        </div>
        <CredentialName name={EXPORT_PASSWORD_NAME} />
        <div className="flex flex-col gap-2">
          <Label htmlFor="export-password">Export password</Label>
          <PasswordInput
            id="export-password"
            name="export-file-password"
            autoComplete="new-password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
            disabled={busy}
          />
        </div>
        <PasswordStrengthMeter password={password} />
        <div className="flex flex-col gap-2">
          <Label htmlFor="repeat-export-password">Repeat export password</Label>
          <PasswordInput
            id="repeat-export-password"
            name="repeat-export-file-password"
            autoComplete="new-password"
            value={confirmation}
            onChange={(event) => setConfirmation(event.target.value)}
            disabled={busy}
          />
        </div>
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={folders}
            onChange={(event) => setFolders(event.target.checked)}
            disabled={busy}
          />
          Include folders, and which account sits in which
        </label>
        <label className="flex items-center gap-2 text-sm">
          <input
            type="checkbox"
            checked={sync}
            onChange={(event) => setSync(event.target.checked)}
            disabled={busy}
          />
          Include sync information, so the new copy carries on syncing
        </label>
        {sync && (
          <Notice tone="warning">
            The file then holds the keys to your sync files — as sensitive as your accounts. Keep
            it as safe as the vault itself, and delete it when you are done.
          </Notice>
        )}
        {cancelled && (
          <Notice tone="info">
            Export cancelled. Nothing was written.
          </Notice>
        )}
        {problem && (
          <Notice tone="error">
            {problem}
          </Notice>
        )}
        <div className="flex gap-2">
          <Button type="submit" disabled={busy || devicePassword === "" || password === ""}>
            {busy ? "Exporting… this takes a few seconds" : "Export"}
          </Button>
          <Button type="button" variant="outline" disabled={busy} onClick={onClose}>
            Cancel
          </Button>
        </div>
      </form>
    </section>
  );
}