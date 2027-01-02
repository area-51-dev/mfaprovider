import { useState } from "react";

import { Notice } from "@/components/notice";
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
import { describeError } from "@/ipc/error-message";
import type { NewerView } from "@/ipc/generated/NewerView";

import { LinuxPreviewNotice } from "./LinuxPreviewNotice";

const MEGABYTE = 1024 * 1024;

/**
 * Says what a newer version brings and what would be downloaded. Nothing is downloaded until the
 * user agrees here (ADR-0061).
 */
export function UpdateDialog({ newer, onClose }: { newer: NewerView; onClose: () => void }) {
  const api = useApi();
  const [percent, setPercent] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { version, notes, download } = newer;
  const busy = percent !== null;

  async function run(action: () => Promise<void>) {
    setError(null);
    try {
      await action();
    } catch (failure) {
      setPercent(null);
      setError(describeError(failure));
    }
  }

  const install = () => {
    setPercent(0);
    void run(() => api.installUpdate(version, setPercent));
  };

  return (
    <Dialog open onOpenChange={(open) => !open && !busy && onClose()}>
      <DialogContent showCloseButton={!busy}>
        <DialogHeader>
          <DialogTitle>Version {version}</DialogTitle>
          <DialogDescription>
            {download
              ? "The app downloads it, locks your accounts, closes and installs it."
              : "This installation cannot update itself. Download the new version from its page."}
          </DialogDescription>
        </DialogHeader>
        <div className="flex max-h-[50vh] flex-col gap-3 overflow-auto">
          <LinuxPreviewNotice />
          {notes && <p className="text-sm whitespace-pre-wrap">{notes}</p>}
        </div>
        {download && (
          <p className="text-sm">
            Download: <span className="break-all font-medium">{download.file}</span> (
            {(download.size / MEGABYTE).toFixed(1)} MB)
          </p>
        )}
        {busy && (
          <p role="status" className="text-sm">
            Downloading… {percent}%
          </p>
        )}
        {error && <Notice tone="error">{error}</Notice>}
        <DialogFooter>
          <Button variant="outline" disabled={busy} onClick={onClose}>
            Later
          </Button>
          {download ? (
            <Button disabled={busy} onClick={install}>
              Download and install
            </Button>
          ) : (
            <Button onClick={() => void run(() => api.openReleasesPage())}>
              Open downloads page
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
