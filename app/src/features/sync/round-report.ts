import type { VaultApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { SyncRoundView } from "@/ipc/generated/SyncRoundView";

export type RoundReport =
  | { kind: "done"; round: SyncRoundView }
  | { kind: "failed"; problem: string };

export async function runRound(api: VaultApi): Promise<RoundReport> {
  try {
    return { kind: "done", round: await api.syncNow() };
  } catch (error) {
    return { kind: "failed", problem: describeError(error) };
  }
}

export function whatHappened({ wrote, local_changed }: SyncRoundView): string {
  if (wrote && local_changed) {
    return "Changes were combined, here and in the file.";
  }
  if (wrote) {
    return "This device's changes are now in the file.";
  }
  return local_changed ? "Changes from the file are now on this device." : "Already up to date.";
}

export function warningsOf(
  round: Pick<
    SyncRoundView,
    "older_than_seen" | "old_password_returned" | "renamed" | "name_clash"
  >,
): string[] {
  const warnings: string[] = [];
  if (round.older_than_seen) {
    warnings.push(
      "The file was older than one this device has seen: your cloud app, or someone else, may have put back an old copy. This device's newer changes were kept.",
    );
  }
  if (round.old_password_returned) {
    warnings.push(
      "An old sync password opens the file again, probably because a device wrote from an old copy. This version of the app cannot change the sync password yet.",
    );
  }
  if (round.renamed) {
    warnings.push(
      `Another device renamed the sync "${round.renamed.from}" to "${round.renamed.to}". This device now uses the new name; so does the name your password manager files its password and secret under.`,
    );
  }
  if (round.name_clash) {
    warnings.push(
      `Another device calls a sync "${round.name_clash}", but a sync on this device already has that name, so this device keeps its own name for it. Rename one of the two so that every device uses the same name.`,
    );
  }
  return warnings;
}
