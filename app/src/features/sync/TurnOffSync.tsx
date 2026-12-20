import { useState } from "react";

import { useApi } from "@/ipc/api-context";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { DevicePasswordForm } from "./DevicePasswordForm";

export function TurnOffSync({
  target,
  onClose,
  onTurnedOff,
}: {
  target: SyncTargetView;
  onClose: () => void;
  onTurnedOff: () => void;
}) {
  const api = useApi();
  const [keepRecords, setKeepRecords] = useState(true);

  return (
    <div className="flex flex-col gap-2 rounded-md border p-3">
      <p className="text-sm">
        The sync file is not deleted, and your other devices keep using it. What about the accounts
        and folders this device keeps in it?
      </p>
      <label className="flex items-center gap-2 text-sm">
        <input
          type="radio"
          name={`leave-${target.id}`}
          checked={keepRecords}
          onChange={() => setKeepRecords(true)}
        />
        Keep them on this device only
      </label>
      <label className="flex items-center gap-2 text-sm">
        <input
          type="radio"
          name={`leave-${target.id}`}
          checked={!keepRecords}
          onChange={() => setKeepRecords(false)}
        />
        Remove them from this device
      </label>
      <DevicePasswordForm
        action="Turn off"
        onCancel={onClose}
        onSubmit={async (password) => {
          await api.syncTurnOff(target.id, password, keepRecords);
          onTurnedOff();
        }}
      />
    </div>
  );
}
