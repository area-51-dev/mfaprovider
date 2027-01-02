import { useState, type FormEvent } from "react";

import { PasswordInput } from "@/components/PasswordInput";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { CredentialName } from "@/features/credentials/CredentialName";
import { syncPasswordName, syncSecretName } from "@/features/credentials/credential-names";
import { useHasCamera } from "@/features/entries/camera";
import { CameraScanner } from "@/features/entries/CameraStep";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { FileFingerprintView } from "@/ipc/generated/FileFingerprintView";
import type { SyncJoinPreview } from "@/ipc/generated/SyncJoinPreview";

import { ChooseSyncFile } from "./ChooseSyncFile";
import { ChosenFile } from "./ChosenFile";
import { describeFingerprint } from "./fingerprint";
import { Problem } from "./Problem";
import { runRound, type RoundReport } from "./round-report";
import { useAttempt } from "./useAttempt";
import { useDropPendingSyncOnLeave } from "./useDropPendingSyncOnLeave";

/**
 * Another device: the existing file, the secret, the sync password, then a preview. The secret
 * and the password are separate forms so that password managers keep them apart (ADR-0021).
 */
export function JoinSync({
  onJoined,
  onCancel,
}: {
  onJoined: (firstRound: RoundReport) => void;
  onCancel: () => void;
}) {
  const api = useApi();
  const [file, setFile] = useState<string | null>(null);
  const [named, setNamed] = useState<{ name: string | null } | null>(null);
  const [readProblem, setReadProblem] = useState<string | null>(null);
  const [secret, setSecret] = useState<string | null>(null);
  const [preview, setPreview] = useState<SyncJoinPreview | null>(null);
  useDropPendingSyncOnLeave();

  function chosen(path: string) {
    setFile(path);
    setNamed(null);
    setReadProblem(null);
    api.syncChosenFingerprint().then(
      ({ name }) => setNamed({ name }),
      (error) => setReadProblem(describeError(error)),
    );
  }

  function step(syncName: string | null) {
    if (preview !== null) {
      return <JoinPreviewStep preview={preview} onJoined={onJoined} />;
    }
    if (secret === null) {
      return <SyncSecretForm syncName={syncName} onSubmit={setSecret} />;
    }
    return (
      <OpenSyncFileForm
        syncName={syncName}
        secret={secret}
        onOpened={(found) => {
          setSecret(null);
          setPreview(found);
        }}
        onChangeSecret={() => setSecret(null)}
      />
    );
  }

  return (
    <div className="flex flex-col gap-3">
      {file === null ? (
        <ChooseSyncFile purpose="open" label="Choose the sync file…" onChosen={chosen} />
      ) : (
        <>
          <ChosenFile file={file} />
          {readProblem !== null && <Problem text={readProblem} />}
          {readProblem === null && named === null && (
            <p className="text-sm text-muted-foreground">Reading the file…</p>
          )}
          {named !== null && (
            <>
              {named.name !== null && (
                <p className="text-sm">
                  Name written in the file, not checked yet: <strong>{named.name}</strong>
                </p>
              )}
              {step(named.name)}
            </>
          )}
        </>
      )}
      <Button variant="outline" className="self-start" onClick={onCancel}>
        Cancel
      </Button>
    </div>
  );
}

function SyncSecretForm({
  syncName,
  onSubmit,
}: {
  syncName: string | null;
  onSubmit: (secret: string) => void;
}) {
  const api = useApi();
  const [secret, setSecret] = useState("");
  const [scanning, setScanning] = useState(false);
  const hasCamera = useHasCamera();

  function submit(event: FormEvent) {
    event.preventDefault();
    onSubmit(secret);
  }

  if (scanning) {
    return (
      <>
        <CameraScanner read={api.syncSecretFromImage} onFound={onSubmit} />
        <Button variant="outline" className="self-start" onClick={() => setScanning(false)}>
          Type it instead
        </Button>
      </>
    );
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <p className="text-sm text-muted-foreground">
        Type the sync secret from your recovery sheet. A device that has joined can also show it.
      </p>
      <CredentialName name={syncSecretName(syncName)} />
      <Label htmlFor="sync-secret">Sync secret</Label>
      <PasswordInput
        id="sync-secret"
        name="sync-secret"
        autoComplete="current-password"
        autoFocus
        value={secret}
        onChange={(event) => setSecret(event.target.value)}
      />
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={secret === ""}>
          Continue
        </Button>
        {hasCamera && (
          <Button type="button" variant="outline" onClick={() => setScanning(true)}>
            Scan its QR code
          </Button>
        )}
      </div>
    </form>
  );
}

function OpenSyncFileForm({
  syncName,
  secret,
  onOpened,
  onChangeSecret,
}: {
  syncName: string | null;
  secret: string;
  onOpened: (preview: SyncJoinPreview) => void;
  onChangeSecret: () => void;
}) {
  const api = useApi();
  const [password, setPassword] = useState("");
  const { busy, problem, attempt } = useAttempt();
  const [seen, setSeen] = useState<FileFingerprintView | null>(null);

  function submit(event: FormEvent) {
    event.preventDefault();
    setSeen(null);
    void attempt(async () => {
      try {
        onOpened(await api.syncPreviewJoin(secret, password));
      } catch (error) {
        api.syncChosenFingerprint().then(setSeen, () => setSeen(null));
        throw error;
      }
    });
  }

  return (
    <form className="flex flex-col gap-2" onSubmit={submit}>
      <CredentialName name={syncPasswordName(syncName)} />
      <Label htmlFor="join-sync-password">Sync password</Label>
      <PasswordInput
        id="join-sync-password"
        name="sync-password"
        autoComplete="current-password"
        autoFocus
        value={password}
        disabled={busy}
        onChange={(event) => setPassword(event.target.value)}
      />
      <Problem text={problem} />
      {problem && seen && (
        <p className="text-sm text-muted-foreground" aria-label="File seen by this device">
          The file this device sees: <strong>{describeFingerprint(seen)}</strong>. On the device
          that already has this sync, open Sync and press "Show file fingerprint" on its card. If
          the two differ, this device sees an older or another file: let your cloud app bring the
          current one, then try again. If they are the same, the password or the secret was typed
          differently.
        </p>
      )}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={busy || password === ""}>
          {busy ? "Opening… this takes a few seconds" : "Open the file"}
        </Button>
        <Button type="button" variant="outline" disabled={busy} onClick={onChangeSecret}>
          Change the sync secret
        </Button>
      </div>
    </form>
  );
}

function JoinPreviewStep({
  preview: { added, duplicates, removed },
  onJoined,
}: {
  preview: SyncJoinPreview;
  onJoined: (firstRound: RoundReport) => void;
}) {
  const api = useApi();
  const { busy, problem, attempt } = useAttempt();

  const join = () =>
    attempt(async () => {
      await api.syncFinishJoin();
      onJoined(await runRound(api));
    });

  return (
    <>
      <ul className="text-sm">
        <li>Accounts added to this device: {added}</li>
        {duplicates > 0 && <li>Already here and not doubled: {duplicates}</li>}
        {removed > 0 && (
          <li className="text-destructive">
            Removed here because they were deleted on another device: {removed}
          </li>
        )}
      </ul>
      <p className="text-sm text-muted-foreground">
        Accounts only this device has are added to the file. This device keeps its own password.
      </p>
      <Problem text={problem} />
      <Button className="self-start" disabled={busy} onClick={() => void join()}>
        Join
      </Button>
    </>
  );
}
