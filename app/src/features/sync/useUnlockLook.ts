import { useEffect, useState } from "react";

import { useApi, type VaultApi } from "@/ipc/api-context";

/** How long one source may take to answer before it is left to the next round. */
export const LOOK_LIMIT_MS = 8_000;
const CLOCK_SLACK_MS = 2_000;

/**
 * Looks at every sync source once after unlocking, without holding anything up, and merges
 * only if one has changes. Null until changes from another device have been merged; then what
 * the history says came in, one line per source (empty if the history could not be read).
 */
export function useUnlockLook(): string[] | null {
  const api = useApi();
  const [arrived, setArrived] = useState<string[] | null>(null);

  useEffect(() => {
    let current = true;
    void mergeWaiting(api).then(
      (merged) => current && setArrived(merged),
      // A failed round shows on the sync icon.
      () => undefined,
    );
    return () => {
      current = false;
    };
  }, [api]);

  return arrived;
}

async function mergeWaiting(api: VaultApi): Promise<string[] | null> {
  const { targets } = await api.syncStatus();
  const answers = await Promise.all(targets.map((target) => hasChanges(api, target.id)));
  const changed = targets.filter((_, index) => answers[index]).map((target) => target.id);
  if (changed.length === 0) {
    return null;
  }
  const startedAt = Date.now();
  const round = await api.syncNow();
  const failed = new Set(round.failed.map((failure) => failure.target));
  if (!changed.some((id) => !failed.has(id))) {
    return null;
  }
  return whatCameIn(api, startedAt);
}

/** The "Came in" lines of the sync rounds written since `since`, each led by its source. */
async function whatCameIn(api: VaultApi, since: number): Promise<string[]> {
  try {
    const events = await api.history();
    return events
      .filter((event) => event.kind === "sync" && event.at_ms >= since - CLOCK_SLACK_MS)
      .flatMap((event) =>
        event.lines
          .filter((line) => line.startsWith("Came in: "))
          .map((line) => `${event.text.split(":")[0]}: ${line.slice("Came in: ".length)}`),
      );
  } catch {
    return [];
  }
}

async function hasChanges(api: VaultApi, target: string): Promise<boolean> {
  let timer: number | undefined;
  const timeout = new Promise<boolean>((resolve) => {
    timer = window.setTimeout(() => resolve(false), LOOK_LIMIT_MS);
  });
  try {
    return await Promise.race([api.syncLook(target).catch(() => false), timeout]);
  } finally {
    window.clearTimeout(timer);
  }
}
