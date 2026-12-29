// Generates every platform icon into app/src-tauri/icons from the two SVGs that
// build-icon.mjs writes. Sizes up to 48 px use the small composition (less padding).
//
//   node scripts/brand/build-platform-icons.mjs
import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const icons = join(root, 'app/src-tauri/icons');
const work = mkdtempSync(join(tmpdir(), 'vyron-icons-'));

function tauriIcon(source, output, ...extra) {
  const result = spawnSync('pnpm', ['exec', 'tauri', 'icon', join(root, source), '-o', output, ...extra], {
    cwd: join(root, 'app'),
    stdio: ['ignore', 'ignore', 'inherit'],
    shell: process.platform === 'win32',
  });
  if (result.status !== 0) throw new Error(`tauri icon failed for ${source}`);
}

/** An .ico file is a small table followed by one PNG per size. */
function writeIco(file, entries) {
  const head = Buffer.alloc(6 + 16 * entries.length);
  head.writeUInt16LE(1, 2);
  head.writeUInt16LE(entries.length, 4);
  let offset = head.length;
  entries.forEach(({ size, png }, i) => {
    const at = 6 + 16 * i;
    head[at] = head[at + 1] = size % 256; // 0 stands for 256
    head.writeUInt16LE(1, at + 4);
    head.writeUInt16LE(32, at + 6);
    head.writeUInt32LE(png.length, at + 8);
    head.writeUInt32LE(offset, at + 12);
    offset += png.length;
  });
  writeFileSync(file, Buffer.concat([head, ...entries.map((entry) => entry.png)]));
}

try {
  tauriIcon('brand/vyron-icon.svg', icons);
  for (const mobile of ['android', 'ios']) rmSync(join(icons, mobile), { recursive: true, force: true });

  const small = join(work, 'small');
  const large = join(work, 'large');
  tauriIcon('brand/vyron-icon-small.svg', small, '--png', '16,24,32,48');
  tauriIcon('brand/vyron-icon.svg', large, '--png', '64,256');
  copyFileSync(join(small, '32x32.png'), join(icons, '32x32.png'));
  const read = (folder, size) => ({ size, png: readFileSync(join(folder, `${size}x${size}.png`)) });
  // 32 first: the desktop shell uses the first entry as the window icon on Windows.
  writeIco(join(icons, 'icon.ico'), [
    read(small, 32), read(small, 16), read(small, 24), read(small, 48), read(large, 64), read(large, 256),
  ]);
  console.log('Icons written to app/src-tauri/icons.');
} finally {
  rmSync(work, { recursive: true, force: true });
}
