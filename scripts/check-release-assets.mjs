#!/usr/bin/env node
// Fails unless a release's files are complete for both platforms, so that a release never goes
// out that an installed copy couldn't update to. Used by .github/workflows/release.yml.
//
//   node scripts/check-release-assets.mjs <folder with the assets> v1.2.0

import { existsSync, readFileSync, statSync } from "node:fs";
import { join } from "node:path";

const DOWNLOADS = ["Snipit-Setup.exe", "Snipit-Setup.msi", "Snipit.dmg"];
/** The updater's name for each kind of machine that Snipit runs on. */
const PLATFORMS = ["windows-x86_64", "darwin-aarch64", "darwin-x86_64"];

const [folder, tag] = process.argv.slice(2);
const problems = [];
const present = (name) =>
  existsSync(join(folder, name)) && statSync(join(folder, name)).size > 0;

for (const name of DOWNLOADS) {
  if (!present(name)) problems.push(`${name} is missing`);
}

if (!present("latest.json")) {
  problems.push("latest.json is missing");
} else {
  const latest = JSON.parse(readFileSync(join(folder, "latest.json"), "utf8"));
  if (`v${latest.version}` !== tag) {
    problems.push(`latest.json is for ${latest.version}, not ${tag}`);
  }
  for (const platform of PLATFORMS) {
    const entry = latest.platforms?.[platform];
    if (!entry) {
      problems.push(`latest.json has no ${platform}`);
      continue;
    }
    const file = decodeURIComponent(entry.url.split("/").pop());
    if (!present(file)) problems.push(`${platform} updates to missing ${file}`);
    if (!entry.signature) problems.push(`${platform} has no signature`);
  }
}

for (const problem of problems) console.error(`::error::${problem}`);
if (problems.length) process.exit(1);
console.log(`Complete: ${[...DOWNLOADS, ...PLATFORMS].join(", ")}`);
