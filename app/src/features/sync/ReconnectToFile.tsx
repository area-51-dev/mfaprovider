import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { ChooseSyncFile } from "./ChooseSyncFile";
import { ChosenFile } from "./ChosenFile";
import { DevicePasswordForm } from "./DevicePasswordForm";

/**
 * Points a sync at its file again, when the file was deleted or renamed, or this device lost
 * its access to it. Only the file of the same sync is taken, and the device password is asked
 * (ADR-0019, ADR-0020).
 */
export function ReconnectToFile({
  target,
  onClose,
  onReconnected,
}: {
  target: SyncTargetView;
  onClose: () => void;
  onReconnected: () => void;
}) {
  const api = useApi();
  const [file, setFile] = useState<string | null>(null);

  if (file === null) {
    return (
      <div className="flex flex-col gap-2">
        <p className="text-sm">
          Pick the sync file of {target.name} again. It has to be the file of this same sync;
          another file is refused.
        </p>
        <ChooseSyncFile purpose="open" label="Choose the file…" onChosen={setFile} />
        <Button variant="outline" className="self-start" onClick={onClose}>
          Cancel
        </Button>
      </div>
    );
  }
  return (
    <div className="flex flex-col gap-2">
      <ChosenFile file={file} />
      <DevicePasswordForm
        action="Reconnect"
        onCancel={onClose}
        onSubmit={async (password) => {
          await api.syncReconnect(target.id, password);
          await api.syncTargetNow(target.id).catch(() => undefined); // a failure shows on the card
          onReconnected();
          onClose();
        }}
      />
    </div>
  );
}
