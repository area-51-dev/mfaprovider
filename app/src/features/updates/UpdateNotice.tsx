import { useEffect, useState } from "react";

import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { loadSettings } from "@/features/settings/settings";
import { useApi } from "@/ipc/api-context";
import type { NewerView } from "@/ipc/generated/NewerView";

import { UpdateDialog } from "./UpdateDialog";

/** Once at every start, says if a newer release exists, unless the user turned that off. */
export function UpdateNotice() {
  const api = useApi();
  const [newer, setNewer] = useState<NewerView | null>(null);
  const [showing, setShowing] = useState(false);

  useEffect(() => {
    if (loadSettings().checkForUpdates) {
      // A start without a network is normal, so a failed check says nothing here.
      api.checkForUpdate().then(
        (update) => setNewer(update.newer),
        () => undefined,
      );
    }
  }, [api]);

  if (newer === null) {
    return null;
  }
  return (
    <>
      <Notice tone="info">
        <div className="flex flex-wrap items-center gap-2">
          <span className="min-w-0 flex-1">Version {newer.version} is available.</span>
          <Button size="sm" onClick={() => setShowing(true)}>
            Show update
          </Button>
          <Button size="sm" variant="outline" onClick={() => setNewer(null)}>
            Later
          </Button>
        </div>
      </Notice>
      {showing && <UpdateDialog newer={newer} onClose={() => setShowing(false)} />}
    </>
  );
}
