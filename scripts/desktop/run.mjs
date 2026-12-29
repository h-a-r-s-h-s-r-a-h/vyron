// Runs a command inside the desktop build container (Linux with WebKitGTK and a virtual
// screen), in the repository folder and as your own user.
//
//   node scripts/desktop/run.mjs cargo test -p vyron-app
//   node scripts/desktop/run.mjs pnpm --dir app tauri build --bundles deb
//
// Build output goes to target/desktop, so it never mixes with builds made outside.
import { spawnSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '../..');
const command = process.argv.slice(2);
if (command.length === 0) {
  console.error('usage: node scripts/desktop/run.mjs <command> [arguments]');
  process.exit(2);
}

function docker(args, stdio) {
  const result = spawnSync('docker', args, { stdio });
  if (result.error) {
    console.error(`docker could not be started: ${result.error.message}`);
    process.exit(2);
  }
  return result.status ?? 1;
}

const image = 'vyron-test/desktop:local';
const context = join(root, 'scripts/desktop');
if (docker(['build', '-q', '-t', image, context], ['ignore', 'ignore', 'inherit']) !== 0) process.exit(2);

const home = join(root, 'target/desktop-home');
mkdirSync(join(home, 'cargo'), { recursive: true });
const user = process.getuid ? ['--user', `${process.getuid()}:${process.getgid()}`] : [];
const env = {
  HOME: home,
  CARGO_HOME: join(home, 'cargo'),
  CARGO_TARGET_DIR: join(root, 'target/desktop'),
  RUSTUP_TOOLCHAIN: '1.99.0',
  CI: 'true',
  // node_modules is shared with the machine: use it as it is, never reinstall it from in here.
  pnpm_config_verify_deps_before_run: 'false',
  APPIMAGE_EXTRACT_AND_RUN: '1',
};
process.exit(
  docker(
    [
      'run', '--rm', '--init', '--label', 'vyron-test=1', '--shm-size', '512m', ...user,
      '-v', `${root}:${root}`, '-w', root,
      ...Object.entries(env).flatMap(([name, value]) => ['-e', `${name}=${value}`]),
      image, ...command,
    ],
    'inherit',
  ),
);
