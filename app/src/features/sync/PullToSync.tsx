import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { SyncRoundView } from "@/ipc/generated/SyncRoundView";
import { cn } from "@/lib/utils";

import { type AttentionKind, STATE_COLOR } from "./auto-status";

import { usePullToSync } from "./usePullToSync";

interface Message {
  kind: AttentionKind;
  text: string;
  /** The cloud app that still has to upload what this round wrote. */
  keeper?: { target: string; app: string };
}

function outcomeOf(round: SyncRoundView): Message {
  if (round.failed.length > 0) {
    const names = round.failed.map((failure) => failure.name).join(", ");
    return { kind: "error", text: `Could not sync: ${names}.` };
  }
  if (
    round.older_than_seen ||
    round.old_password_returned ||
    round.renamed ||
    round.name_clash
  ) {
    return { kind: "warning", text: "Synced, with a warning. Open the Sync screen to read it." };
  }
  return { kind: "ok", text: "Synced." };
}

/** Syncs when the page is pulled down, and says what the gesture will do and how it went. */
export function PullToSync({ enabled }: { enabled: boolean }) {
  const api = useApi();
  const [running, setRunning] = useState(false);
  const [outcome, setOutcome] = useState<Message | null>(null);

  async function sync() {
    setRunning(true);
    setOutcome(null);
    try {
      const round = await api.syncNow();
      setOutcome((await handedOver(round)) ?? outcomeOf(round));
    } catch (error) {
      setOutcome({ kind: "error", text: describeError(error) });
    }
    setRunning(false);
  }

  /** A round that worked and wrote into a cloud app's folder has not reached the cloud yet. */
  async function handedOver(round: SyncRoundView): Promise<Message | null> {
    if (!round.wrote || outcomeOf(round).kind !== "ok") return null;
    const { targets } = await api.syncStatus();
    const kept = targets.find((target) => target.kept_by);
    if (!kept?.kept_by) return null;
    return {
      kind: "pending",
      text: `Saved to ${kept.kept_by} on this phone. It uploads on its own schedule.`,
      keeper: { target: kept.id, app: kept.kept_by },
    };
  }

  async function openKeeper(keeper: { target: string }) {
    try {
      await api.syncOpenKeeper(keeper.target);
    } catch (error) {
      setOutcome({ kind: "error", text: describeError(error) });
    }
  }

  const pull = usePullToSync(() => void sync(), enabled && !running);
  const message: Message | null = running
    ? { kind: "pending", text: "Syncing…" }
    : pull === "ready"
      ? { kind: "pending", text: "Release to sync" }
      : pull === "pulling"
        ? { kind: "pending", text: "Pull down to sync" }
        : outcome;

  if (message === null) return null;
  const keeper = message.keeper;
  return (
    <div aria-live="polite" className="flex flex-col items-center gap-1">
      <p className={cn("text-center text-sm font-bold", STATE_COLOR[message.kind])}>{message.text}</p>
      {keeper && (
        <Button variant="outline" size="sm" onClick={() => void openKeeper(keeper)}>
          Open {keeper.app}
        </Button>
      )}
    </div>
  );
}
