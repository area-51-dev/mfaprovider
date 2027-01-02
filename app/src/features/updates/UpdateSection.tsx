import { useState } from "react";

import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import { isDesktop } from "@/lib/platform";

/** The update settings: a check at every start on a computer, the downloads page everywhere. */
export function UpdateSection({
  checkOnStart,
  onCheckOnStart,
}: {
  checkOnStart: boolean;
  onCheckOnStart: (check: boolean) => void;
}) {
  const api = useApi();
  const [answer, setAnswer] = useState<string | null>(null);

  async function run(action: () => Promise<string | null>) {
    setAnswer(null);
    try {
      setAnswer(await action());
    } catch (error) {
      setAnswer(describeError(error));
    }
  }

  const check = async () => {
    const { newer } = await api.checkForUpdate();
    return newer === null ? "You have the newest version." : `Version ${newer} is available.`;
  };

  return (
    <div className="flex flex-col gap-2">
      {isDesktop() && (
        <>
          <div className="flex items-center gap-2">
            <input
              id="check-for-updates"
              type="checkbox"
              checked={checkOnStart}
              onChange={(event) => onCheckOnStart(event.target.checked)}
            />
            <Label htmlFor="check-for-updates">Check for updates when the app opens</Label>
          </div>
          <p className="text-sm text-muted-foreground">
            Asks GitHub for the list of releases and sends nothing about you or your accounts.
            Nothing is downloaded by itself.
          </p>
        </>
      )}
      <div className="flex flex-wrap gap-2">
        {isDesktop() && (
          <Button variant="outline" onClick={() => void run(check)}>
            Check for updates
          </Button>
        )}
        <Button
          variant="outline"
          onClick={() => void run(() => api.openReleasesPage().then(() => null))}
        >
          Open downloads page
        </Button>
      </div>
      {answer && (
        <p role="status" className="text-sm">
          {answer}
        </p>
      )}
    </div>
  );
}
