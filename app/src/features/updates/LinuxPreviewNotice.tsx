import { Notice } from "@/components/notice";
import { isDesktopLinux } from "@/lib/platform";

import { LINUX_PREVIEW_WARNING } from "./linux-preview";

export function LinuxPreviewNotice() {
  if (!isDesktopLinux()) {
    return null;
  }
  return <Notice tone="warning">{LINUX_PREVIEW_WARNING}</Notice>;
}
