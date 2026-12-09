import { CircleAlert, CircleCheck, Info, TriangleAlert } from "lucide-react";
import type { ReactNode } from "react";

import { cn } from "cn";

export type NoticeTone = "info" | "success" | "warning" | "error";

const TONES: Record<
  NoticeTone,
  { icon: typeof Info; role: "status" | "alert"; classes: string }
> = {
  info: {
    icon: Info,
    role: "status",
    classes: "border-(--notice-info) bg-(--notice-info-bg) text-(--notice-info)",
  },
  success: {
    icon: CircleCheck,
    role: "status",
    classes: "border-(--notice-success) bg-(--notice-success-bg) text-(--notice-success)",
  },
  warning: {
    icon: TriangleAlert,
    role: "alert",
    classes: "border-(--notice-warning) bg-(--notice-warning-bg) text-(--notice-warning)",
  },
  error: {
    icon: CircleAlert,
    role: "alert",
    classes: "border-(--notice-error) bg-(--notice-error-bg) text-(--notice-error)",
  },
};

/**
 * A message to the person: a tinted, bordered box with an icon, so the tone is never told by
 * colour alone. Info and success are polite status messages; warning and error are alerts.
 * `compact` drops the icon and tightens the box for brief feedback such as "Code copied".
 */
export function Notice({
  tone,
  children,
  compact = false,
  className,
  ...rest
}: {
  tone: NoticeTone;
  children: ReactNode;
  compact?: boolean;
  className?: string;
  "aria-label"?: string;
}) {
  const { icon: Icon, role, classes } = TONES[tone];
  return (
    <div
      role={role}
      data-tone={tone}
      className={cn(
        "flex items-start gap-2 rounded-md border text-sm",
        compact ? "w-fit px-2 py-0.5" : "p-2",
        classes,
        className,
      )}
      {...rest}
    >
      {!compact && <Icon aria-hidden className="mt-0.5 size-4 shrink-0" />}
      <div className="min-w-0 flex-1 text-foreground">{children}</div>
    </div>
  );
}
