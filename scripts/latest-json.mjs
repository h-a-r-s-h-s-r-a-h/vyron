// Writes latest.json, the file installed apps read to learn about an update.
//
//   node scripts/latest-json.mjs <folder with installers and .sig files> <version> <address of the folder>
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const [folder, version, address] = process.argv.slice(2);
if (!folder || !version || !address) {
  console.error('usage: node scripts/latest-json.mjs <folder> <version> <address>');
  process.exit(2);
}

/** The file each kind of installation is updated with. The Mac app holds both processors. */
const FILES = [
  ['linux-x86_64', /\.AppImage$/],
  ['linux-x86_64-deb', /\.deb$/],
  ['linux-x86_64-rpm', /\.rpm$/],
  ['windows-x86_64-msi', /\.msi$/],
  ['windows-x86_64', /-setup\.exe$/],
  ['darwin-x86_64', /\.app\.tar\.gz$/],
  ['darwin-aarch64', /\.app\.tar\.gz$/],
];
const names = readdirSync(folder);
const platforms = {};
for (const [platform, pattern] of FILES) {
  const name = names.find((entry) => pattern.test(entry));
  if (!name || !names.includes(`${name}.sig`)) continue;
  platforms[platform] = {
    signature: readFileSync(join(folder, `${name}.sig`), 'utf8').trim(),
    url: `${address}/${encodeURIComponent(name)}`,
  };
}
if (Object.keys(platforms).length === 0) {
  console.error('No signed installer was found.');
  process.exit(1);
}
const latest = { version, pub_date: new Date().toISOString(), platforms };
writeFileSync(join(folder, 'latest.json'), `${JSON.stringify(latest, null, 2)}\n`);
console.log(`latest.json names ${Object.keys(platforms).join(', ')}.`);
