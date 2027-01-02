import { describe, expect, it } from "vitest";

import {
  compareVersions,
  loadSeenVersion,
  notesFor,
  saveSeenVersion,
  unseenNotes,
  whatsNewVersions,
} from "./whats-new";

describe("the what's-new notes", () => {
  it("has notes for the version the dialog ships in, and none for unknown ones", () => {
    expect(notesFor("0.14.0")).not.toBeNull();
    expect(notesFor("9.9.9")).toBeNull();
  });

  it("compares versions numerically, segment by segment", () => {
    expect(compareVersions("0.9.0", "0.10.0")).toBeLessThan(0);
    expect(compareVersions("0.15.0", "0.14.0")).toBeGreaterThan(0);
    expect(compareVersions("1.0.0", "0.15.0")).toBeGreaterThan(0);
    expect(compareVersions("0.14.0", "0.14.0")).toBe(0);
  });

  it("lists the notes a device has not seen, newest first, and nothing once it saw them", () => {
    expect(unseenNotes(null).map((entry) => entry.version)).toEqual(["0.19.0", "0.18.0", "0.17.0", "0.16.0", "0.15.0", "0.14.0"]);
    expect(unseenNotes("0.15.0").map((entry) => entry.version)).toEqual(["0.19.0", "0.18.0", "0.17.0", "0.16.0"]);
    expect(unseenNotes("0.13.0").map((entry) => entry.version)).toEqual(["0.19.0", "0.18.0", "0.17.0", "0.16.0", "0.15.0", "0.14.0"]);
    expect(unseenNotes("0.19.0")).toEqual([]);
    expect(unseenNotes(null)[0].notes.length).toBeGreaterThan(1);
  });

  it("remembers the shown version across reads", () => {
    expect(loadSeenVersion()).toBeNull();
    saveSeenVersion("0.14.0");
    expect(loadSeenVersion()).toBe("0.14.0");
  });

  it("lists versions newest first, comparing each number on its own", () => {
    const versions = whatsNewVersions({
      "0.9.0": ["a"],
      "0.10.0": ["b"],
      "0.14.0": ["c"],
      "1.0.0": ["d"],
    });
    expect(versions).toEqual(["1.0.0", "0.14.0", "0.10.0", "0.9.0"]);
  });

  it("ships the current release among the listed versions", () => {
    expect(whatsNewVersions()).toContain("0.14.0");
  });
});