import { useEffect, useRef, useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import type { RevealedSyncSecret } from "@/ipc/generated/RevealedSyncSecret";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { DevicePasswordForm } from "./DevicePasswordForm";
import { SyncSecretSheet } from "./SyncSecretSheet";

export const SECRET_VISIBLE_MS = 60_000;

type Phase = { kind: "asking" } | { kind: "shown"; secret: RevealedSyncSecret };

/** Shows a sync target's secret again, for another device or a new recovery sheet. */
export function ShowSyncSecret({
  target,
  onClose,
}: {
  target: SyncTargetView;
  onClose: () => void;
}) {
  const api = useApi();
  const [phase, setPhase] = useState<Phase>({ kind: "asking" });

  const shown = phase.kind === "shown";
  // Held aside: the screen passes a new `onClose` at every refresh, which must not restart the minute.
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  });
  useEffect(() => {
    if (!shown) {
      return;
    }
    const timer = setTimeout(() => close.current(), SECRET_VISIBLE_MS);
    return () => clearTimeout(timer);
  }, [shown]);

  switch (phase.kind) {
    case "asking":
      return (
        <DevicePasswordForm
          action="Show"
          onCancel={onClose}
          onSubmit={async (password) =>
            setPhase({ kind: "shown", secret: await api.syncRevealSecret(target.id, password) })
          }
        />
      );
    case "shown":
      return (
        <div className="flex flex-col gap-2">
          <p className="text-sm">The sync secret (hides itself in a minute):</p>
          <SyncSecretSheet secret={phase.secret} syncName={target.name} />
          <Button variant="outline" className="self-start" onClick={onClose}>
            Hide
          </Button>
        </div>
      );
  }
}
