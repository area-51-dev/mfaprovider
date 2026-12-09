const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

const plural = (count: number, unit: string) => `${count} ${unit}${count === 1 ? "" : "s"} ago`;

/** How long before `now` something happened, in words; a date once it is a month or more. */
export function timeAgo(ms: number, now = Date.now()): string {
  const passed = Math.max(0, now - ms);
  if (passed < MINUTE) return "just now";
  if (passed < HOUR) return plural(Math.floor(passed / MINUTE), "minute");
  if (passed < DAY) return plural(Math.floor(passed / HOUR), "hour");
  if (passed < 30 * DAY) return plural(Math.floor(passed / DAY), "day");
  return new Date(ms).toLocaleDateString();
}
