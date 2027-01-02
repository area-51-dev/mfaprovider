import { useEffect, useState } from "react";

import { useApi } from "@/ipc/api-context";

const LOAD_FAILED = "The licences could not be loaded. They are also in the project on GitHub.";

/** The licences of everything bundled in the app, loaded only when asked for. */
export function ThirdPartyNotices() {
  const api = useApi();
  const [text, setText] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .thirdPartyNotices()
      .then((notices) => !cancelled && setText(notices))
      .catch(() => !cancelled && setText(LOAD_FAILED));
    return () => {
      cancelled = true;
    };
  }, [api]);

  return (
    <pre
      aria-label="Third-party licences"
      tabIndex={0}
      className="max-h-80 overflow-auto rounded-md border p-2 text-xs whitespace-pre-wrap"
    >
      {text ?? "Loading…"}
    </pre>
  );
}
