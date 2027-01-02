import { useEffect, useState } from "react";

import { Notice } from "@/components/notice";
import { Button } from "@/components/ui/button";
import { loadSettings } from "@/features/settings/settings";
import { useApi } from "@/ipc/api-context";

/** Once at every start, says if a newer release exists, unless the user turned that off. */
export function UpdateNotice() {
  const api = useApi();
  const [newer, setNewer] = useState<string | null>(null);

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
    <Notice tone="info">
      <div className="flex flex-wrap items-center gap-2">
        <span className="min-w-0 flex-1">Version {newer} is available.</span>
        <Button size="sm" onClick={() => void api.openReleasesPage().catch(() => undefined)}>
          Open downloads
        </Button>
        <Button size="sm" variant="outline" onClick={() => setNewer(null)}>
          Later
        </Button>
      </div>
    </Notice>
  );
}
