import { FolderOpen, History, KeyRound, Lock, RefreshCw, type LucideIcon } from "lucide-react";
import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Notice } from "@/components/notice";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { HistoryEventView } from "@/ipc/generated/HistoryEventView";
import { timeAgo } from "@/lib/time-ago";

function lastMarked(events: HistoryEventView[], since: number | undefined): number {
  if (since === undefined) return -1;
  return events.reduce((last, event, place) => (event.at_ms >= since ? place : last), -1);
}

function bringIntoView(element: HTMLLIElement | null) {
  element?.scrollIntoView?.({ block: "center" });
}

const KIND_ICON: Record<string, LucideIcon> = {
  sync: RefreshCw,
  account: KeyRound,
  folder: FolderOpen,
  vault: Lock,
};

/**
 * What happened on this device, newest first: syncs and what they did, and changes. Entries
 * from `since` on are marked, and the oldest of them is brought into view.
 */
export function HistoryScreen({ onClose, since }: { onClose: () => void; since?: number }) {
  const api = useApi();
  const [events, setEvents] = useState<HistoryEventView[] | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [asking, setAsking] = useState(false);
  const [reads, setReads] = useState(0);

  useEffect(() => {
    let current = true;
    api.history().then(
      (found) => {
        if (!current) return;
        setEvents(found);
        setProblem(null);
      },
      (failure: unknown) => {
        if (current) setProblem(describeError(failure));
      },
    );
    return () => {
      current = false;
    };
  }, [api, reads]);

  async function clear() {
    setAsking(false);
    try {
      await api.clearHistory();
      setReads((count) => count + 1);
    } catch (failure) {
      setProblem(describeError(failure));
    }
  }

  return (
    <section aria-label="History" className="flex flex-col gap-3">
      <h2 className="flex items-center gap-2 text-lg font-semibold">
        <History className="size-5" /> History
      </h2>
      <p className="text-sm text-muted-foreground">
        Kept on this device only, inside the encrypted vault. It holds names and counts, never
        codes or secrets.
      </p>
      {problem && (
        <Notice tone="error">
          {problem}
        </Notice>
      )}
      {events?.length === 0 && <p className="text-muted-foreground">Nothing has happened yet.</p>}
      {events && events.length > 0 && (
        <ul aria-label="History" className="flex flex-col gap-2">
          {events.map((event, place) => {
            const Icon = KIND_ICON[event.kind] ?? Lock;
            const marked = since !== undefined && event.at_ms >= since;
            return (
              <li
                key={`${event.at_ms}-${place}`}
                ref={place === lastMarked(events, since) ? bringIntoView : undefined}
                aria-current={marked ? "true" : undefined}
                className={`flex gap-2 rounded-md border p-2 text-sm ${marked ? "border-primary bg-primary/10" : ""}`}
              >
                <Icon className="mt-0.5 size-4 shrink-0 text-muted-foreground" />
                <div className="flex min-w-0 flex-col gap-1">
                  <span className="font-medium">{event.text}</span>
                  {event.lines.map((line) => (
                    <span key={line} className="text-muted-foreground">
                      {line}
                    </span>
                  ))}
                  <span
                    className="text-xs text-muted-foreground"
                    title={new Date(event.at_ms).toLocaleString()}
                  >
                    {timeAgo(event.at_ms)}
                  </span>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {events && events.length > 0 && !asking && (
        <Button variant="outline" className="self-start" onClick={() => setAsking(true)}>
          Clear history
        </Button>
      )}
      {asking && (
        <Notice tone="error">
          <div className="flex flex-col gap-2">
            <p>
              This removes the whole history on this device, including the names of deleted accounts.
              Your accounts are not touched.
            </p>
            <div className="flex gap-2">
              <Button size="sm" variant="destructive" onClick={() => void clear()}>
                Yes, clear it
              </Button>
              <Button size="sm" variant="outline" onClick={() => setAsking(false)}>
                Keep it
              </Button>
            </div>
          </div>
        </Notice>
      )}
      <Button variant="outline" className="self-start" onClick={onClose}>
        Done
      </Button>
    </section>
  );
}
