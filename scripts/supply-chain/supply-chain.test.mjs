import assert from "node:assert/strict";
import { test } from "node:test";

import { renderNotices } from "./notices.mjs";
import { renderSbom } from "./sbom.mjs";

const crate = { ecosystem: "cargo", name: "serde", version: "1.0.0", license: "MIT OR Apache-2.0", dir: "serde" };
const scoped = { ecosystem: "npm", name: "@tauri-apps/api", version: "2.0.0", license: "MIT", dir: "api" };
const unlicensed = { ecosystem: "cargo", name: "odd", version: "0.1.0", license: null, dir: "odd" };
const texts = { serde: ["MIT text"], api: ["MIT text"], odd: [] };
const readTexts = (dir) => texts[dir];

test("a licence text shared by several components is written once, naming all of them", () => {
  const notices = renderNotices([crate, scoped], readTexts);
  assert.equal(notices.split("MIT text").length - 1, 1);
  assert.match(notices, /Applies to: serde 1\.0\.0, @tauri-apps\/api 2\.0\.0/);
});

test("a component without a declared licence is still listed", () => {
  assert.match(renderNotices([unlicensed], readTexts), /odd 0\.1\.0 \(cargo\) - no licence declared/);
});

test("a component whose package has no licence file is named in its own section", () => {
  const section = renderNotices([crate, unlicensed], readTexts).split("Components that ship no licence file")[1];
  assert.match(section, /odd 0\.1\.0/);
  assert.doesNotMatch(section, /serde/);
});

test("a licence that is not an SPDX expression is kept as a name", () => {
  const odd = { ...crate, name: "x", license: "SEE LICENSE IN LICENSE.md" };
  const bom = JSON.parse(renderSbom([odd], "1.0.0", "2026-01-01T00:00:00Z"));
  assert.deepEqual(bom.components[0].licenses, [{ license: { name: "SEE LICENSE IN LICENSE.md" } }]);
});

test("the bill of materials names every component with a package URL and its licence", () => {
  const bom = JSON.parse(renderSbom([crate, scoped, unlicensed], "1.2.3", "2026-01-01T00:00:00Z"));
  assert.equal(bom.bomFormat, "CycloneDX");
  assert.equal(bom.metadata.component.version, "1.2.3");
  assert.deepEqual(
    bom.components.map((c) => c.purl),
    ["pkg:cargo/serde@1.0.0", "pkg:npm/%40tauri-apps/api@2.0.0", "pkg:cargo/odd@0.1.0"],
  );
  assert.equal(bom.components[0].licenses[0].expression, "MIT OR Apache-2.0");
  assert.equal(bom.components[2].licenses, undefined);
});
