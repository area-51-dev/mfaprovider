import { Notice } from "@/components/notice";
import { isDesktopLinux } from "@/lib/platform";

/** The Linux build runs on a pre-release of the framework it is built with (ADR-0060). */
export function LinuxPreviewNotice() {
  if (!isDesktopLinux()) {
    return null;
  }
  return (
    <Notice tone="warning">
      This Linux version is a preview: it is built on a pre-release of Tauri 3. Keep another way
      to sign in to your accounts.
    </Notice>
  );
}
