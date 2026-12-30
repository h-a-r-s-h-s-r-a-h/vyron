// Runs every check that must pass before a commit to the main line.
//
//   pnpm check            everything
//   pnpm check:quick      leaves out the browser tests and the desktop shell
//
// A check that cannot run here is reported as SKIPPED, never as passed.
// Lanes run at the same time; the checks inside a lane run one after another, because they
// share a build folder or need the result of the one before.
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, readdirSync } from 'node:fs';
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
/** Compiling uses every core; the browser tests beside it measure time and go first. */
const compile = (...args) => (shell ? cargo(...args) : ['nice', ['-n', '10', 'cargo', ...args], root]);

// Where the desktop shell can be compiled: here, in the build container, or nowhere.
const guiHere = process.platform !== 'linux' || works('pkg-config', ['--exists', 'webkit2gtk-4.1']);
const guiContainer = !guiHere && !ci && works('docker', ['version']);
const desktop = (...args) =>
  guiHere ? ['cargo', args, root] : [process.execPath, ['scripts/desktop/run.mjs', 'cargo', ...args], root];
const noGui = !guiHere && !guiContainer && 'needs the GUI libraries or Docker (docs/guides/SETUP.md)';

const words = process.env.VYRON_RULE0_WORDS ?? join(homedir(), '.config/vyron-dev/rule0-words.txt');
const noWords = !existsSync(words) && 'the word list is not set up (docs/guides/RULE0.md)';
const isQuick = quick && 'left out by --quick';

// Each file is a program of its own.
const coreTests = readdirSync(join(root, 'crates/vyron-core/tests'))
  .filter((file) => file.endsWith('.rs'))
  .map((file) => file.slice(0, -3))
  .map((name) => [`core: ${name}`, cargo('test', '-p', 'vyron-core', '--test', name)]);
/** More at the same time would only wait for each other's containers. */
const MAX_TOGETHER = 3;
/** On a build machine a check that hangs would use up its hours and show nothing. */
const MAX_MINUTES = 20;

const lanes = [
  [
    ['banned words', node('scripts/rule0-scan.mjs', '--tree'), noWords],
    ['contrast', node('scripts/check-contrast.mjs')],
    ['rust format', cargo('fmt', '--all', '--check')],
  ],
  [
    ['rust lint', compile('clippy', '--all-targets', '--', '-D', 'warnings')],
    ['rust test build', compile('test', '--no-run')],
    // Separate programs with containers of their own, so they can run side by side.
    {
      together: [
        ['rust unit tests', cargo('test', '-p', 'vyron-core', '--lib', '--bins')],
        ...coreTests,
        ['test servers', cargo('test', '-p', 'vyron-testkit')],
      ],
    },
  ],
  [
    ['browser tests', pnpm('e2e', '--grep-invert', '@timing'), isQuick],
    ['interface types', pnpm('typecheck')],
  ],
  [
    ['interface lint', pnpm('lint')],
    ['interface tests', pnpm('test')],
  ],
  [
    // The desktop shell embeds the built interface, so the build comes first.
    ['interface build', pnpm('build')],
    ['desktop lint', desktop('clippy', '-p', 'vyron-app', '--all-targets', '--', '-D', 'warnings'), isQuick || noGui],
    ['desktop tests', desktop('test', '-p', 'vyron-app'), isQuick || noGui],
  ],
];

// Starting a container adds a network interface, and the browser then drops the requests it is
// making (ERR_NETWORK_CHANGED). So checks that use containers wait for the browser tests.
const USES_CONTAINERS = [...coreTests.map(([name]) => name), 'test servers', 'desktop lint', 'desktop tests'];
let browserTestsEnded;
const afterBrowserTests = new Promise((resolve) => (browserTestsEnded = resolve));

const results = [];

/** Ends a program and what it has started. */
function end(child) {
  if (shell) spawnSync('taskkill', ['/pid', String(child.pid), '/t', '/f'], { stdio: 'ignore' });
  else process.kill(-child.pid, 'SIGKILL');
}

/** Runs one check, keeps its output together, and prints it when the check has ended. */
function run([name, [command, args, cwd], skip]) {
  if (skip) {
    results.push(['SKIPPED', name, skip]);
    return Promise.resolve();
  }
  return new Promise((resolve) => {
    const started = Date.now();
    const output = [];
    const child = spawn(command, args, { cwd, stdio: ['ignore', 'pipe', 'pipe'], shell: shell && command === 'pnpm', detached: ci && !shell });
    const limit =
      ci &&
      setTimeout(() => {
        output.push(Buffer.from(`\nstopped after ${MAX_MINUTES} minutes`));
        end(child);
      }, MAX_MINUTES * 60_000);
    child.stdout.on('data', (chunk) => output.push(chunk));
    child.stderr.on('data', (chunk) => output.push(chunk));
    const finish = (ok) => {
      clearTimeout(limit);
      const seconds = `${((Date.now() - started) / 1000).toFixed(1)} s`;
      results.push([ok ? 'ok' : 'FAILED', name, seconds]);
      console.log(`\n=== ${name} (${ok ? 'ok' : 'FAILED'}, ${seconds})\n${Buffer.concat(output)}`);
      resolve();
    };
    child.on('error', (error) => {
      output.push(Buffer.from(error.message));
      finish(false);
    });
    child.on('close', (status) => finish(status === 0));
  });
}

const together = (step) => step.together ?? [step];

async function runInTurn(check) {
  if (USES_CONTAINERS.includes(check[0])) await afterBrowserTests;
  await run(check);
  if (check[0] === 'browser tests') browserTestsEnded();
}

await Promise.all(
  lanes.map(async (lane) => {
    for (const step of lane) {
      const waiting = [...together(step)];
      const worker = async () => {
        for (let check = waiting.shift(); check; check = waiting.shift()) await runInTurn(check);
      };
      await Promise.all(Array.from({ length: MAX_TOGETHER }, worker));
    }
  }),
);

// Counts late frames, so nothing else may run at the same time.
const timing = ['smooth scrolling', pnpm('e2e', '--grep', '@timing'), isQuick ||
  (ci && 'shared build machines are too slow to measure on')];
await run(timing);

console.log('\n=== summary');
const order = [...lanes.flat().flatMap(together), timing].map(([name]) => name);
results.sort((a, b) => order.indexOf(a[1]) - order.indexOf(b[1]));
for (const [state, name, note] of results) console.log(`${state.padEnd(8)} ${name.padEnd(16)} ${note}`);
process.exit(results.length === order.length && results.every(([state]) => state !== 'FAILED') ? 0 : 1);
