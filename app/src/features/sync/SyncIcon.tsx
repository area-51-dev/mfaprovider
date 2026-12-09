import { Button } from "@/components/ui/button";
import type { AutoSyncView } from "@/ipc/generated/AutoSyncView";

import { attentionOf, STATE_COLOR, STATE_ICON } from "./auto-status";

/** The top-bar sync icon: green when the last round worked, otherwise an error, a warning or waiting. */
export function SyncIcon({ auto, onOpen }: { auto: AutoSyncView; onOpen: () => void }) {
  const { kind, text } = attentionOf(auto);
  const Icon = STATE_ICON[kind];
  return (
    <Button
      variant="outline"
      size="icon"
      className="ml-auto"
      aria-label={`${kind === "ok" ? "Synced" : "Sync needs attention"}: ${text}`}
      title={text}
      onClick={onOpen}
    >
      <Icon className={STATE_COLOR[kind]} />
    </Button>
  );
}
