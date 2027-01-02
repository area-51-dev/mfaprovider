import { ItemBadge } from "@/components/ItemCard";

import { DEFAULT_COLOR, DEFAULT_ICON, FOLDER_ICONS } from "./look-options";

/** Whole class names, because the styling tool only keeps names it can read in the source. */
const BADGE: Record<string, string> = {
  blue: "bg-blue-500/15 text-blue-700 dark:text-blue-300",
  gray: "bg-gray-500/15 text-gray-700 dark:text-gray-300",
  red: "bg-red-500/15 text-red-700 dark:text-red-300",
  orange: "bg-orange-500/15 text-orange-700 dark:text-orange-300",
  amber: "bg-amber-500/15 text-amber-700 dark:text-amber-300",
  green: "bg-green-500/15 text-green-700 dark:text-green-300",
  teal: "bg-teal-500/15 text-teal-700 dark:text-teal-300",
  purple: "bg-purple-500/15 text-purple-700 dark:text-purple-300",
  pink: "bg-pink-500/15 text-pink-700 dark:text-pink-300",
};

/** A name this version does not know (from a newer app) falls back to the default look.
 * A stored icon image stands in for the named icon. */
export function FolderBadge({
  color,
  icon,
  image = null,
}: {
  color: string;
  icon: string;
  image?: string | null;
}) {
  const look = BADGE[color] ?? BADGE[DEFAULT_COLOR];
  if (image !== null) {
    return (
      <span
        aria-hidden
        className={`flex size-10 shrink-0 items-center justify-center overflow-hidden rounded-lg ${look}`}
      >
        <img src={`data:image/png;base64,${image}`} alt="" className="size-full object-contain" />
      </span>
    );
  }
  const Icon = FOLDER_ICONS[icon] ?? FOLDER_ICONS[DEFAULT_ICON];
  return (
    <ItemBadge className={look}>
      <Icon className="size-5" />
    </ItemBadge>
  );
}
