import { useEffect, useState } from "react";

/** The licences of everything bundled in the app, loaded only when asked for. */
export function ThirdPartyNotices() {
  const [text, setText] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void import("./third-party-notices.txt?raw").then((module) => !cancelled && setText(module.default));
    return () => {
      cancelled = true;
    };
  }, []);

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
