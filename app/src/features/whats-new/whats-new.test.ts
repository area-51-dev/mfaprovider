import { describe, expect, it } from "vitest";

import {
  loadSeenVersion,
  notesFor,
  saveSeenVersion,
  showWhatsNew,
  whatsNewVersions,
} from "./whats-new";

describe("the what's-new notes", () => {
  it("has notes for the version the dialog ships in, and none for unknown ones", () => {
    expect(notesFor("0.14.0")).not.toBeNull();
    expect(notesFor("9.9.9")).toBeNull();
  });

  it("shows for a version the device has not seen, and not for one it has", () => {
    expect(showWhatsNew(null, "0.14.0")).toBe(true);
    expect(showWhatsNew("0.13.0", "0.14.0")).toBe(true);
    expect(showWhatsNew("0.14.0", "0.14.0")).toBe(false);
    expect(showWhatsNew(null, "9.9.9")).toBe(false);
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