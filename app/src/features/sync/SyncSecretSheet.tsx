import { useState } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { CredentialName } from "@/features/credentials/CredentialName";
import { syncSecretName } from "@/features/credentials/credential-names";
import { copyWithAutoClear, CLIPBOARD_CLEAR_MS } from "@/features/entries/clipboard";
import { useApi } from "@/ipc/api-context";
import type { RevealedSyncSecret } from "@/ipc/generated/RevealedSyncSecret";
import { svgSource } from "@/lib/svg-source";

/**
 * What the recovery sheet holds: the sync secret, as text and as a QR code. `syncName` is the
 * name a password manager files it under.
 */
export function SyncSecretSheet({
  secret,
  syncName,
}: {
  secret: RevealedSyncSecret;
  syncName: string | null;
}) {
  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <code aria-label="Sync secret" className="break-all font-mono text-lg">
        {secret.sync_secret_text}
      </code>
      {secret.qr_svg !== null && (
        <img
          alt="QR code of the sync secret"
          src={svgSource(secret.qr_svg)}
          className="size-56 self-center rounded-md bg-white"
        />
      )}
      <CopySecret secret={secret.sync_secret_text} />
      <SaveInPasswordManager secret={secret.sync_secret_text} syncName={syncName} />
      <p className="text-sm text-muted-foreground">
        It holds no password. Keep it offline and apart from the sync password. If you lose all your
        devices and this secret, nobody can open the sync file.
      </p>
    </div>
  );
}

/**
 * A form of its own that holds only the secret, so a password manager can offer to save it under
 * its own name (ADR-0021). Sending it removes the form: that is when managers decide to ask.
 * The manager's own screen may cover the app, which must not lock it (ADR-0028).
 */
function CopySecret({ secret }: { secret: string }) {
  const [copied, setCopied] = useState<boolean | null>(null);

  async function copy() {
    setCopied(await copyWithAutoClear(secret).then(() => true, () => false));
  }

  return (
    <div className="flex flex-col gap-1">
      <Button type="button" variant="outline" className="self-start" onClick={() => void copy()}>
        Copy secret
      </Button>
      {copied === true && (
        <p role="status" className="text-sm text-muted-foreground">
          Copied. The clipboard is emptied in {CLIPBOARD_CLEAR_MS / 1000} seconds, but a clipboard
          history (Windows Win+V, a cloud clipboard, a phone's keyboard or preview) may keep a
          copy. Paste it into your password manager and check the history.
        </p>
      )}
      {copied === false && (
        <p role="alert" className="text-sm text-destructive">
          The secret could not be copied.
        </p>
      )}
    </div>
  );
}

function SaveInPasswordManager({ secret, syncName }: { secret: string; syncName: string | null }) {
  const api = useApi();
  const [sent, setSent] = useState(false);

  if (sent) {
    return (
      <p className="text-sm text-muted-foreground">
        Sent to your password manager, if it offered to save.
      </p>
    );
  }
  return (
    <form
      className="flex flex-col gap-2"
      onSubmit={(event) => {
        event.preventDefault();
        void api.expectSystemScreen().finally(() => setSent(true));
      }}
    >
      <CredentialName name={syncSecretName(syncName)} />
      <PasswordInput
        name="sync-secret"
        autoComplete="new-password"
        aria-label="Sync secret, for your password manager"
        value={secret}
        onChange={() => undefined}
      />
      <Button type="submit" variant="outline" className="self-start">
        Save in my password manager
      </Button>
    </form>
  );
}
