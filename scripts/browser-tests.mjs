// Runs the browser tests. On Linux they get a network of their own where that is allowed: a
// container that starts on the same computer would otherwise break every page that is loading.
import { spawnSync } from 'node:child_process';

const tests = ['exec', 'playwright', 'test', ...process.argv.slice(2)];
const inOwnNetwork = ['-rn', 'sh', '-c', 'ip link set lo up && exec "$@"', 'sh'];

const alone =
  process.platform === 'linux' &&
  spawnSync('unshare', [...inOwnNetwork, 'true'], { stdio: 'ignore' }).status === 0;
const [program, ...args] = alone
  ? ['unshare', ...inOwnNetwork, 'pnpm', ...tests]
  : ['pnpm', ...tests];
const { status } = spawnSync(program, args, {
  stdio: 'inherit',
  cwd: new URL('../app', import.meta.url),
  shell: process.platform === 'win32',
});
process.exit(status ?? 1);
