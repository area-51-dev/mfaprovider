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
  "0.15.0": [
    "Update notices can be shown or hidden in Settings; the notes stay under About either way.",
    "When several updates arrived at once, the notes list every version you missed, newest first.",
  ],
  "0.16.0": [
    "Give accounts and folders your own icons, and accounts a website.",
  ],
  "0.19.0": [
    "A copied code is now cleared from the clipboard even while you are in another app.",
    "Settings can delete this device's vault. Your sync files are not touched.",
  ],
  "0.18.0": [
    "On a computer the app can update itself: it shows what is new and what it would download, and does nothing until you agree.",
    "A phone installed from Google Play links to its page there.",
    "On Windows the app locks when the computer sleeps or you lock the screen.",
  ],
  "0.17.0": [
    "Moving accounts between syncs now moves them in the sync files too, and asks you first.",
    "Deleting a folder no longer changes where its accounts sync.",
    "On a computer the app checks for a newer version when it opens. You can turn this off in Settings.",
    "A shown sync secret hides itself again after a minute.",
  ],
};

const SEEN_KEY = "mfa-whats-new-seen";

/** The notes for `version`, or null when this version has none. */
export function notesFor(version: string): readonly string[] | null {
  return WHATS_NEW[version] ?? null;
}

/** Negative when `a` is older than `b`, positive when newer, 0 when equal; each number on its own. */
export function compareVersions(a: string, b: string): number {
  const part = (version: string, index: number) => Number(version.split(".")[index] ?? 0);
  for (let index = 0; index < 3; index += 1) {
    const difference = part(a, index) - part(b, index);
    if (difference !== 0) {
      return difference;
    }
  }
  return 0;
}

/** Every version with notes, newest first — the order the About page lists them in. */
export function whatsNewVersions(source: Record<string, readonly string[]> = WHATS_NEW): string[] {
  return Object.keys(source).sort((a, b) => compareVersions(b, a));
}

/** One version's notes for the dialog. */
export interface ReleaseNotes {
  version: string;
  notes: readonly string[];
}

/**
 * The notes a device has not seen: every version newer than the last one it saw, newest first, or
 * all of them when it never saw any. A device that updates past a version without seeing its notes
 * still gets them, instead of skipping ahead.
 */
export function unseenNotes(stored: string | null): ReleaseNotes[] {
  return whatsNewVersions()
    .filter((version) => stored === null || compareVersions(version, stored) > 0)
    .map((version) => ({ version, notes: notesFor(version) ?? [] }));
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