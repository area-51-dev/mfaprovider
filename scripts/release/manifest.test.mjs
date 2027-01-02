import assert from "node:assert/strict";
import { test } from "node:test";

import { manifest } from "./manifest.mjs";

const build = (files) =>
  manifest({
    files,
    signatureOf: (file) => `signature of ${file}\n`,
    tag: "v1.2.0",
    repository: "owner/app",
    notes: "notes",
  });

test("each signed package is listed under the platform it updates", () => {
  const { version, platforms } = build([
    "App_1.2.0_x64-setup.exe",
    "App_1.2.0_x64-setup.exe.sig",
    "App_1.2.0_amd64.deb",
    "App_1.2.0_amd64.deb.sig",
    "app.apk",
  ]);
  assert.equal(version, "1.2.0");
  assert.deepEqual(Object.keys(platforms).sort(), [
    "linux-x86_64-deb",
    "windows-x86_64",
    "windows-x86_64-nsis",
  ]);
  assert.deepEqual(platforms["linux-x86_64-deb"], {
    url: "https://github.com/owner/app/releases/download/v1.2.0/App_1.2.0_amd64.deb",
    signature: "signature of App_1.2.0_amd64.deb",
  });
});

test("an unsigned package is left out, and a release without any is refused", () => {
  assert.throws(() => build(["App.msi"]), /no signed package/);
});

test("two packages for one platform are refused", () => {
  assert.throws(() => build(["a.deb", "a.deb.sig", "b.deb", "b.deb.sig"]), /two packages/);
});
