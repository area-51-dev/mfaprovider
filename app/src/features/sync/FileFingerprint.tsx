import { useState } from "react";

import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { FileFingerprintView } from "@/ipc/generated/FileFingerprintView";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { Problem } from "./Problem";

export function describeFingerprint({ fingerprint, size_bytes }: FileFingerprintView): string {
  return `${fingerprint}, ${size_bytes.toLocaleString("en")} bytes`;
}

/**
 * Shows what identifies the sync file this device reads, for comparing with another device
 * that cannot open it: the same fingerprint on both means the same file, a different one means
 * the other device sees an older or another file.
 */
export function FileFingerprint({ target }: { target: SyncTargetView }) {
  const api = useApi();
  const [shown, setShown] = useState<FileFingerprintView | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function show() {
    setBusy(true);
    setProblem(null);
    try {
      setShown(await api.syncFileFingerprint(target.id));
    } catch (error) {
      setShown(null);
      setProblem(describeError(error));
    }
    setBusy(false);
  }

  return (
    <>
      <Button
        variant="outline"
        className="self-start"
        disabled={busy}
        aria-label={`Show the file fingerprint of ${target.name}`}
        onClick={() => void show()}
      >
        {busy ? "Reading the file…" : "Show file fingerprint"}
      </Button>
      {shown && (
        <Notice tone="info" aria-label={`File fingerprint of ${target.name}`}>
          File fingerprint: <strong>{describeFingerprint(shown)}</strong>. A device that cannot
          open this sync shows the fingerprint of the file it sees; if the two are not the same,
          it sees an older or another file.
        </Notice>
      )}
      <Problem text={problem} />
    </>
  );
}
