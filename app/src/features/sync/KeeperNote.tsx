import { useState } from "react";

import { Button } from "@/components/ui/button";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import type { SyncTargetView } from "@/ipc/generated/SyncTargetView";

import { Problem } from "./Problem";

/** What a sync on this target really does when a cloud app keeps its file, and the way to that app. */
export function KeeperNote({ target }: { target: SyncTargetView }) {
  const api = useApi();
  const [problem, setProblem] = useState<string | null>(null);
  const app = target.kept_by;
  if (!app) return null;

  async function open() {
    try {
      setProblem(null);
      await api.syncOpenKeeper(target.id);
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  return (
    <div className="flex flex-col gap-2 text-sm">
      <p className="text-muted-foreground">
        A sync here hands the file to {app}, which uploads it on its own schedule. If the other
        device does not see a change yet, open {app} so that it can upload.
      </p>
      <Problem text={problem} />
      <Button variant="outline" className="self-start" onClick={() => void open()}>
        Open {app}
      </Button>
    </div>
  );
}
