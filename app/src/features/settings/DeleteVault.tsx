import { useState, type FormEvent } from "react";

import { Notice } from "@/components/notice";
import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { devicePasswordName } from "@/features/credentials/credential-names";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { DeletePreviewView } from "@/ipc/generated/DeletePreviewView";

/** The settings entry that removes this device's vault (ADR-0063). */
export function DeleteVault({ onDeleted }: { onDeleted: () => void }) {
  const api = useApi();
  const [preview, setPreview] = useState<DeletePreviewView | null>(null);
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function ask() {
    setError(null);
    try {
      setPreview(await api.deletePreview());
    } catch (failure) {
      setError(describeError(failure));
    }
  }

  async function remove(event: FormEvent) {
    event.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await api.deleteVault(password);
      onDeleted();
    } catch (failure) {
      setError(describeError(failure));
      setBusy(false);
    }
  }

  const cancel = () => {
    setPreview(null);
    setPassword("");
    setError(null);
  };

  return (
    <div className="flex flex-col gap-2">
      {preview === null ? (
        <Button variant="outline" className="self-start" onClick={() => void ask()}>
          Delete vault…
        </Button>
      ) : (
        <form className="flex flex-col gap-2" onSubmit={(event) => void remove(event)}>
          <Warning preview={preview} />
          <CredentialName name={devicePasswordName()} />
          <Label htmlFor="delete-vault-password">Device password</Label>
          <PasswordInput
            id="delete-vault-password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
          <div className="flex gap-2">
            <Button type="submit" variant="destructive" disabled={busy || password === ""}>
              Delete this vault
            </Button>
            <Button type="button" variant="outline" disabled={busy} onClick={cancel}>
              Keep it
            </Button>
          </div>
        </form>
      )}
      {error && <Notice tone="error">{error}</Notice>}
    </div>
  );
}

function Warning({ preview: { accounts, only_here, syncs } }: { preview: DeletePreviewView }) {
  return (
    <Notice tone="warning">
      <p>
        This removes the vault from this device and cannot be undone. Sync files are not changed, and
        other devices keep their accounts.
      </p>
      {only_here > 0 && (
        <p>
          {only_here} of {accounts} accounts are only on this device and will be gone for good.
        </p>
      )}
      {syncs.length > 0 && (
        <p>
          To join {syncs.join(", ")} again you need the sync secret and sync password. The secret is
          stored in this vault, so note it first (Sync, Show sync secret).
        </p>
      )}
    </Notice>
  );
}
