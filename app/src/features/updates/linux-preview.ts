/** What is risky about the Linux build, shown wherever the user decides to use it (ADR-0060). */
export const LINUX_PREVIEW_WARNING =
  "This Linux version is built on an alpha (pre-release) of Tauri 3, the framework that draws its window. " +
  "We moved to it to fix a known flaw in a library the old version used. It has had little testing on Linux: " +
  "it may fail to start, close unexpectedly or show broken screens. Your accounts are stored and encrypted " +
  "as before, but keep another way to sign in, such as recovery codes or a second device.";

const ACCEPTED_KEY = "mfa-linux-preview-accepted";

export function linuxWarningAccepted(): boolean {
  try {
    return window.localStorage.getItem(ACCEPTED_KEY) === "yes";
  } catch {
    return false;
  }
}

export function acceptLinuxWarning(): void {
  try {
    window.localStorage.setItem(ACCEPTED_KEY, "yes");
  } catch {
    // It is then asked again at the next start.
  }
}
