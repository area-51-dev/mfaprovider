import { describe, expect, it } from "vitest";

import { timeAgo } from "./time-ago";

const NOW = 1_700_000_000_000;
const minutes = (count: number) => NOW - count * 60_000;

describe("timeAgo", () => {
  it("says just now within the first minute, and for a time in the future", () => {
    expect(timeAgo(NOW - 30_000, NOW)).toBe("just now");
    expect(timeAgo(NOW + 5_000, NOW)).toBe("just now");
  });

  it("counts minutes, hours and days, singular for one", () => {
    expect(timeAgo(minutes(1), NOW)).toBe("1 minute ago");
    expect(timeAgo(minutes(59), NOW)).toBe("59 minutes ago");
    expect(timeAgo(minutes(60), NOW)).toBe("1 hour ago");
    expect(timeAgo(minutes(60 * 23), NOW)).toBe("23 hours ago");
    expect(timeAgo(minutes(60 * 24 * 2), NOW)).toBe("2 days ago");
  });

  it("gives a date after a month", () => {
    const old = minutes(60 * 24 * 40);
    expect(timeAgo(old, NOW)).toBe(new Date(old).toLocaleDateString());
  });
});
