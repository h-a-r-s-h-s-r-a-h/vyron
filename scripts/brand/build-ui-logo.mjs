// Makes the smaller logo of the interface from the owner's picture: 768×512, twice the size it
// is shown at. The full picture takes four times the memory once it is decoded.
//
//   node scripts/brand/build-ui-logo.mjs      needs Chrome or Chromium (or CHROME=/path)
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const work = mkdtempSync(join(tmpdir(), 'vyron-logo-'));
try {
  const page = join(work, 'logo.html');
  const picture = join(work, 'logo.png');
  const logo = pathToFileURL(join(root, 'brand/vyron-logo.png'));
  writeFileSync(page, `<!doctype html><body style="margin:0"><img src="${logo}" style="display:block;width:768px">`);
  const browsers = process.env.CHROME ? [process.env.CHROME] : ['google-chrome', 'chromium', 'chrome'];
  const made = browsers.some(
    (browser) =>
      spawnSync(browser, [
        '--headless=new', '--hide-scrollbars', '--force-device-scale-factor=1', '--window-size=768,512',
        '--default-background-color=00000000', `--user-data-dir=${join(work, 'profile')}`,
        `--screenshot=${picture}`, pathToFileURL(page).href,
      ]).status === 0,
  );
  if (!made) throw new Error('No Chrome or Chromium was found. Set CHROME to its path.');
  const strip = [join(root, 'scripts/brand/strip-png-metadata.mjs'), picture, join(root, 'brand/vyron-logo-small.png')];
  if (spawnSync(process.execPath, strip, { stdio: 'inherit' }).status !== 0) process.exit(1);
} finally {
  rmSync(work, { recursive: true, force: true });
}
