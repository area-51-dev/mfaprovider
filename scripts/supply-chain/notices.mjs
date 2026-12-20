import { readdirSync, readFileSync, statSync } from "node:fs";
import path from "node:path";

const LICENCE_FILE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;

export function readLicenceTexts(dir) {
  return readdirSync(dir)
    .filter((file) => LICENCE_FILE.test(file) && statSync(path.join(dir, file)).isFile())
    .sort()
    .map((file) => readFileSync(path.join(dir, file), "utf8").replace(/\r\n/g, "\n").trim())
    .filter((text) => text.length > 0);
}

function groupByText(dependencies, readTexts) {
  const groups = new Map();
  for (const dependency of dependencies) {
    for (const text of readTexts(dependency.dir)) {
      if (!groups.has(text)) groups.set(text, []);
      groups.get(text).push(`${dependency.name} ${dependency.version}`);
    }
  }
  return groups;
}

function componentLine(d) {
  return `${d.name} ${d.version} (${d.ecosystem}) - ${d.license ?? "no licence declared"}`;
}

/** The text shipped with the app: every component with its licence, then each distinct licence text once. */
export function renderNotices(dependencies, readTexts = readLicenceTexts) {
  const components = dependencies.map(componentLine).join("\n");
  const withoutFile = dependencies.filter((d) => readTexts(d.dir).length === 0).map(componentLine);
  const texts = [...groupByText(dependencies, readTexts)]
    .map(([text, users]) => `Applies to: ${users.join(", ")}\n\n${text}`)
    .join("\n\n----------------------------------------\n\n");
  return [
    "Third-party software in mfa-provider",
    "====================================",
    "mfa-provider is licensed AGPL-3.0-or-later. It includes the components below, each under its own licence.",
    "",
    "Components",
    "----------",
    components,
    "",
    "Licence texts",
    "-------------",
    texts,
    "",
    "Components that ship no licence file",
    "------------------------------------",
    "These packages name their licence but include no text of it. The licence they name applies.",
    withoutFile.join("\n") || "(none)",
    "",
  ].join("\n");
}
