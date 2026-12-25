/**
 * Short, user-facing notes per version, shown once in the what's-new dialog (TASK-0085). The app
 * has no network permission, so the notes travel with it; add an entry with every release. A
 * version without an entry shows no dialog.
 */
export const WHATS_NEW: Record<string, readonly string[]> = {
  "0.14.0": [
    "Save the whole vault to one encrypted file and move it to any device or app copy.",
    "Codes or folders that exist twice are listed together in one notice, and folders that share a name can be merged in one go.",
    "Accounts that produce the same code are marked on their card; the mark shows every account that holds the code.",
    "This what's-new dialog appears after every update.",
  ],
};

const SEEN_KEY = "mfa-whats-new-seen";

/** The notes for `version`, or null when this version has none. */
export function notesFor(version: string): readonly string[] | null {
  return WHATS_NEW[version] ?? null;
}

/** Every version with notes, newest first — the order the About page lists them in. */
export function whatsNewVersions(source: Record<string, readonly string[]> = WHATS_NEW): string[] {
  const part = (version: string, index: number) => Number(version.split(".")[index] ?? 0);
  const byNewness = (a: string, b: string) => {
    for (let index = 0; index < 3; index += 1) {
      const difference = part(b, index) - part(a, index);
      if (difference !== 0) {
        return difference;
      }
    }
    return 0;
  };
  return Object.keys(source).sort(byNewness);
}

/** The version whose notes the device has already shown; null when it has never shown any. */
export function loadSeenVersion(): string | null {
  try {
    const stored = window.localStorage.getItem(SEEN_KEY);
    return stored === null || stored === "" ? null : stored;
  } catch {
    return null;
  }
}

export function saveSeenVersion(version: string): void {
  try {
    window.localStorage.setItem(SEEN_KEY, version);
  } catch {
    // The dialog then appears again at the next start, which is harmless.
  }
}

/** Whether the dialog should appear for `current`: it has notes, and this device has not shown them. */
export function showWhatsNew(stored: string | null, current: string): boolean {
  return notesFor(current) !== null && stored !== current;
}