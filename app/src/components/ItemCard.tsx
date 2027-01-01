import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

/**
 * The one card shape accounts and folders share, on every screen: badge, title and edit button
 * on the first line, what belongs to the card on the second.
 */
export const CARD_CLASS =
  "flex min-h-24 flex-wrap content-start items-center gap-x-2 gap-y-1 rounded-xl border p-2.5";

/** The title of a card: larger and bolder than the text around it, so names are easy to read. */
export const CARD_TITLE_CLASS = "truncate text-base font-semibold";

export function ItemBadge({ className, children }: { className?: string; children: ReactNode }) {
  return (
    <span
      aria-hidden
      className={cn(
        "flex size-10 shrink-0 items-center justify-center rounded-lg bg-muted text-base font-semibold text-muted-foreground",
        className,
      )}
    >
      {children}
    </span>
  );
}

/** The item's badge: its stored icon image (always PNG) when there is one, the fallback when not. */
export function ItemIcon({ image, fallback }: { image: string | null; fallback: ReactNode }) {
  if (image === null) {
    return <ItemBadge>{fallback}</ItemBadge>;
  }
  return (
    <span
      aria-hidden
      className="flex size-10 shrink-0 items-center justify-center overflow-hidden rounded-lg bg-muted"
    >
      <img src={`data:image/png;base64,${image}`} alt="" className="size-full object-contain" />
    </span>
  );
}

