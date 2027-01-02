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
import { acceptLinuxWarning, linuxWarningAccepted } from "@/features/updates/linux-preview";
import { LinuxPreviewNotice } from "@/features/updates/LinuxPreviewNotice";
import { isDesktopLinux } from "@/lib/platform";

import { type ReleaseNotes, loadSeenVersion, saveSeenVersion, unseenNotes } from "./whats-new";

/**
 * Shows the notes a device has not seen, once, after an update (TASK-0085, TASK-0086). Settings can
 * turn the notice off; the versions are only remembered once the dialog is closed, so a start that
 * never reaches the dialog shows them again. On Linux it also carries the preview warning, which
 * no setting hides and only "I understand" closes (TASK-0097).
 */
export function WhatsNew() {
  const [entries, setEntries] = useState<ReleaseNotes[]>(() =>
    loadSettings().showUpdateNotices ? unseenNotes(loadSeenVersion()) : [],
  );
  const [warning, setWarning] = useState(() => isDesktopLinux() && !linuxWarningAccepted());

  if (entries.length === 0 && !warning) {
    return null;
  }
  const latest = entries[0]?.version;
  const close = () => {
    if (latest !== undefined) {
      saveSeenVersion(latest);
    }
    if (warning) {
      acceptLinuxWarning();
    }
    setEntries([]);
    setWarning(false);
  };
  return (
    <Dialog open onOpenChange={(next) => !next && !warning && close()}>
      <DialogContent showCloseButton={!warning}>
        <DialogHeader>
          <DialogTitle>What&apos;s new</DialogTitle>
          <DialogDescription>
            {entries.length > 1
              ? "What changed in the versions you have not seen."
              : latest === undefined
                ? "Please read this before you go on."
                : `What changed in ${latest}.`}
          </DialogDescription>
        </DialogHeader>
        <div className="flex max-h-[60vh] flex-col gap-3 overflow-auto">
          {warning && <LinuxPreviewNotice />}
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
          <Button onClick={close}>{warning ? "I understand" : "Got it"}</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
