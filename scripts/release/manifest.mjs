// Writes the update manifest the app reads (ADR-0061):
//   node scripts/release/manifest.mjs <dist folder> <tag> <repository> <notes file>
// Every package with a signature next to it (<name>.sig) is listed under the platform it updates.
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const PLATFORMS = [
  [/-setup\.exe$/, ["windows-x86_64-nsis", "windows-x86_64"]],
  [/\.msi$/, ["windows-x86_64-msi"]],
  [/\.AppImage$/, ["linux-x86_64-appimage"]],
  [/\.deb$/, ["linux-x86_64-deb"]],
  [/\.rpm$/, ["linux-x86_64-rpm"]],
];

export function manifest({ files, signatureOf, tag, repository, notes }) {
  const platforms = {};
  for (const file of files) {
    const match = PLATFORMS.find(([pattern]) => pattern.test(file));
    if (!match || !files.includes(`${file}.sig`)) continue;
    const url = `https://github.com/${repository}/releases/download/${tag}/${file}`;
    for (const platform of match[1]) {
      if (platforms[platform]) throw new Error(`two packages for ${platform}`);
      platforms[platform] = { url, signature: signatureOf(file).trim() };
    }
  }
  if (Object.keys(platforms).length === 0) throw new Error("no signed package found");
  return { version: tag.replace(/^v/, ""), notes, platforms };
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [dist, tag, repository, notesFile] = process.argv.slice(2);
  const result = manifest({
    files: readdirSync(dist),
    signatureOf: (file) => readFileSync(path.join(dist, `${file}.sig`), "utf8"),
    tag,
    repository,
    notes: readFileSync(notesFile, "utf8"),
  });
  writeFileSync(path.join(dist, "latest.json"), `${JSON.stringify(result, null, 2)}\n`);
}
