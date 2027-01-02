import { useEffect, useState } from "react";

import { Button } from "@/components/ui/button";
import { Notice } from "@/components/notice";
import { useApi } from "@/ipc/api-context";
import { describeError } from "@/ipc/error-message";
import { LinuxPreviewNotice } from "@/features/updates/LinuxPreviewNotice";
import { notesFor, whatsNewVersions } from "@/features/whats-new/whats-new";

import { ThirdPartyNotices } from "./ThirdPartyNotices";

/** What the app is, which version it is, and where its source lives. */
export function AboutScreen() {
  const api = useApi();
  const [version, setVersion] = useState<string | null>(null);
  const [problem, setProblem] = useState<string | null>(null);
  const [showLicences, setShowLicences] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api
      .appVersion()
      .then((found) => !cancelled && setVersion(found))
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [api]);

  async function openProjectPage() {
    setProblem(null);
    try {
      // The browser covers the app for a moment; that must not lock it (ADR-0028, ADR-0033).
      await api.expectSystemScreen();
      await api.openProjectPage();
    } catch (error) {
      setProblem(describeError(error));
    }
  }

  return (
    <section aria-label="About" className="flex flex-col gap-3">
      <h2 className="text-lg font-semibold">About mfa-provider</h2>
      <p className="text-sm">
        An authenticator for time-based and counter-based codes. Your accounts stay in an encrypted
        vault on your devices, and there is no server of ours.
      </p>
      <dl className="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1 text-sm">
        <dt className="text-muted-foreground">Version</dt>
        <dd>{version ?? "…"}</dd>
        <dt className="text-muted-foreground">Licence</dt>
        <dd>AGPL-3.0-or-later</dd>
      </dl>
      <div className="flex flex-wrap gap-2">
        <Button variant="outline" onClick={() => void openProjectPage()}>
          Project on GitHub
        </Button>
        <Button variant="outline" onClick={() => setShowLicences((shown) => !shown)}>
          {showLicences ? "Hide third-party licences" : "Third-party licences"}
        </Button>
      </div>
      <div aria-label="What's new" className="flex flex-col gap-1">
        <h3 className="text-sm font-semibold">What's new</h3>
        <LinuxPreviewNotice />
        {whatsNewVersions().map((released, index) => (
          <details key={released} open={index === 0} className="text-sm">
            <summary className="cursor-pointer">{released}</summary>
            <ul className="mt-1 list-disc pl-5">
              {(notesFor(released) ?? []).map((note) => (
                <li key={note}>{note}</li>
              ))}
            </ul>
          </details>
        ))}
      </div>
      {showLicences && <ThirdPartyNotices />}
      {problem && (
        <Notice tone="error">
          {problem}
        </Notice>
      )}
    </section>
  );
}
