import { useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { loadSettings } from "@/features/settings/settings";

import { type ReleaseNotes, loadSeenVersion, saveSeenVersion, unseenNotes } from "./whats-new";

/**
 * Shows the notes a device has not seen, once, after an update (TASK-0085, TASK-0086). Settings can
 * turn the notice off; the versions are only remembered once the dialog is closed, so a start that
 * never reaches the dialog shows them again.
 */
export function WhatsNew() {
  const [entries, setEntries] = useState<ReleaseNotes[]>(() =>
    loadSettings().showUpdateNotices ? unseenNotes(loadSeenVersion()) : [],
  );

  if (entries.length === 0) {
    return null;
  }
  const latest = entries[0].version;
  const close = () => {
    saveSeenVersion(latest);
    setEntries([]);
  };
  return (
    <Dialog open onOpenChange={(next) => !next && close()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>What&apos;s new</DialogTitle>
          <DialogDescription>
            {entries.length === 1
              ? `What changed in ${latest}.`
              : "What changed in the versions you have not seen."}
          </DialogDescription>
        </DialogHeader>
        <div className="flex max-h-[60vh] flex-col gap-3 overflow-auto">
          {entries.map((entry) => (
            <section key={entry.version}>
              <h3 className="text-sm font-semibold">{entry.version}</h3>
              <ul className="mt-1 list-disc pl-4">
                {entry.notes.map((note) => (
                  <li key={note}>{note}</li>
                ))}
              </ul>
            </section>
          ))}
        </div>
        <DialogFooter>
          <Button onClick={close}>Got it</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}