// Runs every check that must pass before a commit to the main line.
//
//   pnpm check            everything
//   pnpm check:quick      leaves out the browser tests and the desktop shell
//
// A check that cannot run here is reported as SKIPPED, never as passed.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';
import { homedir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const app = join(root, 'app');
const quick = process.argv.includes('--quick');
const ci = Boolean(process.env.CI);
const shell = process.platform === 'win32';

const works = (command, args) => spawnSync(command, args, { stdio: 'ignore', shell }).status === 0;
const node = (...args) => [process.execPath, args, root];
const pnpm = (...args) => ['pnpm', args, app];
const cargo = (...args) => ['cargo', args, root];

// Where the desktop shell can be compiled: here, in the build container, or nowhere.
const guiHere = process.platform !== 'linux' || works('pkg-config', ['--exists', 'webkit2gtk-4.1']);
const guiContainer = !guiHere && !ci && works('docker', ['version']);
const desktop = (...args) =>
  guiHere ? ['cargo', args, root] : [process.execPath, ['scripts/desktop/run.mjs', 'cargo', ...args], root];
const noGui = !guiHere && !guiContainer && 'needs the GUI libraries or Docker (docs/guides/SETUP.md)';

const words = process.env.VYRON_RULE0_WORDS ?? join(homedir(), '.config/vyron-dev/rule0-words.txt');
const noWords = !existsSync(words) && 'the word list is not set up (docs/guides/RULE0.md)';
const isQuick = quick && 'left out by --quick';

const checks = [
  ['banned words', node('scripts/rule0-scan.mjs', '--tree'), noWords],
  ['contrast', node('scripts/check-contrast.mjs')],
  ['rust format', cargo('fmt', '--all', '--check')],
  ['rust lint', cargo('clippy', '--all-targets', '--', '-D', 'warnings')],
  ['rust tests', cargo('test')],
  ['interface types', pnpm('typecheck')],
  ['interface lint', pnpm('lint')],
  ['interface tests', pnpm('test')],
  ['interface build', pnpm('build')],
  ['browser tests', pnpm('e2e'), isQuick],
  ['desktop lint', desktop('clippy', '-p', 'vyron-app', '--all-targets', '--', '-D', 'warnings'), isQuick || noGui],
  ['desktop tests', desktop('test', '-p', 'vyron-app'), isQuick || noGui],
];

const results = [];
for (const [name, [command, args, cwd], skip] of checks) {
  if (skip) {
    results.push(['SKIPPED', name, skip]);
    continue;
  }
  console.log(`\n=== ${name}`);
  const started = Date.now();
  const { status } = spawnSync(command, args, { cwd, stdio: 'inherit', shell: shell && command === 'pnpm' });
  results.push([status === 0 ? 'ok' : 'FAILED', name, `${((Date.now() - started) / 1000).toFixed(1)} s`]);
}

console.log('\n=== summary');
for (const [state, name, note] of results) console.log(`${state.padEnd(8)} ${name.padEnd(16)} ${note}`);
process.exit(results.some(([state]) => state === 'FAILED') ? 1 : 0);
