import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { useApi } from "@/ipc/api-context";

import { loadSeenVersion, notesFor, saveSeenVersion } from "./whats-new";

/**
 * Shows the current version's notes once per version, after an update (TASK-0085). Dismissable,
 * and the version is only remembered once the dialog is closed, so a start that never reaches the
 * dialog shows it again.
 */
export function WhatsNew() {
  const api = useApi();
  const [version, setVersion] = useState<string | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let current = true;
    api
      .appVersion()
      .then((found) => {
        if (!current) {
          return;
        }
        setVersion(found);
        setOpen(notesFor(found) !== null && loadSeenVersion() !== found);
      })
      .catch(() => undefined);
    return () => {
      current = false;
    };
  }, [api]);

  const notes = version === null ? null : notesFor(version);
  if (!open || version === null || notes === null) {
    return null;
  }
  const close = () => {
    saveSeenVersion(version);
    setOpen(false);
  };
  return (
    <Dialog open={open} onOpenChange={(next) => !next && close()}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>What&apos;s new in {version}</DialogTitle>
          <DialogDescription>What changed in this version.</DialogDescription>
        </DialogHeader>
        <ul className="flex list-disc flex-col gap-2 pl-4">
          {notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
        <DialogFooter>
          <Button onClick={close}>Got it</Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}