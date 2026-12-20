import { useState } from "react";

import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { DevicePasswordForm } from "./DevicePasswordForm";
import { NewSyncPasswordForm } from "./NewSyncPasswordForm";

type Phase =
  | { kind: "hidden" }
  | { kind: "choosing" }
  | { kind: "confirming"; password: string }
  | { kind: "changed" };

const INTRO =
  "Choose a new sync password: a long passphrase you use nowhere else. The old password is " +
  "not needed, so this also works if you have lost it. Devices that have joined carry on; a " +
  "new device joins with the new password.";

/**
 * Locks a sync's file with a new sync password. This device holds the keys, so the old
 * password is not asked for; the device password is, as for anything that changes sync
 * (ADR-0020).
 */
export function ChangeSyncPassword({
  target,
  onChanged,
}: {
  target: SyncTargetView;
  onChanged: () => void;
}) {
  const api = useApi();
  const [phase, setPhase] = useState<Phase>({ kind: "hidden" });
  const hide = () => setPhase({ kind: "hidden" });

  switch (phase.kind) {
    case "choosing":
      return (
        <NewSyncPasswordForm
          intro={INTRO}
          passwordLabel="New sync password"
          repeatLabel="Repeat new sync password"
          onCancel={hide}
          onSubmit={async (password) => setPhase({ kind: "confirming", password })}
        />
      );
    case "confirming":
      return (
        <div className="flex flex-col gap-2">
          <p className="text-sm text-muted-foreground">
            Confirm with the device password. Making the new lock takes a few seconds.
          </p>
          <DevicePasswordForm
            action="Change sync password"
            onCancel={hide}
            onSubmit={async (devicePassword) => {
              await api.syncChangePassword(target.id, devicePassword, phase.password);
              setPhase({ kind: "changed" });
              onChanged();
            }}
          />
        </div>
      );
    default:
      return (
        <>
          {phase.kind === "changed" && (
            <Notice tone="success">
              The sync password was changed. Devices that have joined carry on; a new device
              joins with the new password.
            </Notice>
          )}
          <Button
            variant="outline"
            className="self-start"
            aria-label={`Change the sync password of ${target.name}`}
            onClick={() => setPhase({ kind: "choosing" })}
          >
            Change sync password…
          </Button>
        </>
      );
  }
}
