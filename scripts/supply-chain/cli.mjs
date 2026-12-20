#!/usr/bin/env node
// notices [--check]  writes (or verifies) the licence text bundled into the app
// sbom <file>        writes the CycloneDX bill of materials
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

import { collectDependencies } from "./collect.mjs";
import { renderNotices } from "./notices.mjs";
import { renderSbom } from "./sbom.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..", "..");
const noticesFile = path.join(root, "app", "src", "features", "about", "third-party-notices.txt");
const [command, argument] = process.argv.slice(2);

function writeNotices(check) {
  const text = renderNotices(collectDependencies(root));
  if (!check) return writeFileSync(noticesFile, text);
  const committed = readFileSync(noticesFile, "utf8").replaceAll("\r\n", "\n");
  if (committed !== text) {
    console.error("third-party-notices.txt is out of date: run `node scripts/supply-chain/cli.mjs notices` and commit it.");
    process.exit(1);
  }
}

function writeSbom(file) {
  const appVersion = JSON.parse(readFileSync(path.join(root, "app", "src-tauri", "tauri.conf.json"), "utf8")).version;
  mkdirSync(path.dirname(path.resolve(file)), { recursive: true });
  writeFileSync(file, renderSbom(collectDependencies(root), appVersion, new Date().toISOString()));
}

if (command === "notices" && (argument === undefined || argument === "--check")) writeNotices(argument === "--check");
else if (command === "sbom" && argument) writeSbom(argument);
else {
  console.error("usage: cli.mjs notices [--check] | sbom <file>");
  process.exit(2);
}
