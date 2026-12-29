#!/usr/bin/env node
// Rule 0 scan: fails when a banned word appears in the repository.
//
// The word list is private and lives OUTSIDE the repository, one JavaScript
// regular expression per line. It must never be committed.
//   default path : ~/.config/vyron-dev/rule0-words.txt
//   override     : VYRON_RULE0_WORDS=/path/to/list
//
// Usage:
//   node scripts/rule0-scan.mjs --staged            what is about to be committed
//   node scripts/rule0-scan.mjs --tree              every file git would track
//   node scripts/rule0-scan.mjs --history           every commit, author, ref and blob
//   node scripts/rule0-scan.mjs --message <file>    a commit message file
//   add --allow-missing-list to exit 0 (with a warning) when the list is absent
//
// See docs/guides/RULE0.md for the full procedure.

import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, join } from 'node:path';

const LOCKFILES = new Set(['Cargo.lock', 'pnpm-lock.yaml', 'package-lock.json', 'yarn.lock']);
const MAX_FILE_BYTES = 64 * 1024 * 1024;

const args = process.argv.slice(2);
const has = (flag) => args.includes(flag);
const valueOf = (flag) => {
  const i = args.indexOf(flag);
  return i >= 0 ? args[i + 1] : undefined;
};

function git(gitArgs, options = {}) {
  const result = spawnSync('git', gitArgs, { maxBuffer: 1024 * 1024 * 1024, ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) {
    throw new Error(`git ${gitArgs.join(' ')} failed: ${result.stderr?.toString() ?? ''}`);
  }
  return result.stdout;
}

function loadPatterns() {
  const path = process.env.VYRON_RULE0_WORDS ?? join(homedir(), '.config', 'vyron-dev', 'rule0-words.txt');
  if (!existsSync(path)) {
    const message = `Rule 0 word list not found at ${path}. See docs/guides/RULE0.md.`;
    if (has('--allow-missing-list')) {
      console.warn(`warning: ${message} Scan skipped.`);
      process.exit(0);
    }
    console.error(`error: ${message}`);
    process.exit(2);
  }
  const patterns = [];
  for (const raw of readFileSync(path, 'utf8').split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith('#')) continue;
    patterns.push(new RegExp(line, 'i'));
  }
  if (patterns.length === 0) {
    console.error(`error: the word list at ${path} is empty.`);
    process.exit(2);
  }
  return patterns;
}

const patterns = loadPatterns();
const failures = [];
const tolerated = [];

function record(where, text, lockfile) {
  for (const pattern of patterns) {
    const match = pattern.exec(text);
    if (match) {
      (lockfile ? tolerated : failures).push(`${where}: "${match[0]}"`);
      return;
    }
  }
}

// Text is decoded as latin1 so that binary files (image metadata) are scanned too.
function scanContent(label, buffer) {
  const lockfile = LOCKFILES.has(basename(label.split('@').pop()));
  const lines = buffer.toString('latin1').split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    record(`${label}:${i + 1}`, lines[i], lockfile);
  }
}

function scanName(kind, name) {
  record(`${kind} name "${name}"`, name, false);
}

function splitZ(buffer) {
  return buffer.toString('utf8').split('\0').filter(Boolean);
}

function scanStaged() {
  const files = splitZ(git(['diff', '--cached', '--name-only', '--diff-filter=ACMR', '-z']));
  for (const file of files) {
    scanName('file', file);
    scanContent(file, git(['show', `:${file}`]));
  }
  return files.length;
}

function scanTree() {
  const files = splitZ(git(['ls-files', '-z', '-co', '--exclude-standard']));
  let scanned = 0;
  for (const file of files) {
    scanName('file', file);
    if (!existsSync(file)) continue;
    const stat = statSync(file);
    if (!stat.isFile() || stat.size > MAX_FILE_BYTES) continue;
    scanContent(file, readFileSync(file));
    scanned += 1;
  }
  return scanned;
}

function scanHistory() {
  const refs = git(['for-each-ref', '--format=%(refname)']).toString('utf8').split('\n').filter(Boolean);
  for (const ref of refs) scanName('ref', ref);
  if (refs.length === 0) return 0;

  const log = git(['log', '--all', '--format=%H%x00%an <%ae>%x00%cn <%ce>%x00%B%x01']).toString('utf8');
  let commits = 0;
  for (const entry of log.split('\x01')) {
    const [hash, author, committer, body] = entry.replace(/^\n/, '').split('\0');
    if (!hash) continue;
    commits += 1;
    const short = hash.slice(0, 10);
    record(`commit ${short} author`, author, false);
    record(`commit ${short} committer`, committer, false);
    (body ?? '').split('\n').forEach((line, i) => record(`commit ${short} message:${i + 1}`, line, false));
  }

  const tags = git(['tag', '-l', '--format=%(refname:short)%00%(contents)%01']).toString('utf8');
  for (const entry of tags.split('\x01')) {
    const [name, contents] = entry.replace(/^\n/, '').split('\0');
    if (name) record(`tag ${name} message`, contents ?? '', false);
  }

  // Every blob and every path that ever existed in any commit.
  const objects = git(['rev-list', '--all', '--objects']).toString('utf8').split('\n').filter(Boolean);
  const paths = new Map();
  for (const line of objects) {
    const space = line.indexOf(' ');
    if (space < 0) continue;
    const path = line.slice(space + 1);
    if (path) paths.set(line.slice(0, space), path);
  }
  for (const path of new Set(paths.values())) scanName('historic path', path);

  const ids = [...paths.keys()];
  const batch = spawnSync('git', ['cat-file', '--batch'], {
    input: `${ids.join('\n')}\n`,
    maxBuffer: 4 * 1024 * 1024 * 1024,
  });
  if (batch.status !== 0) throw new Error('git cat-file --batch failed');
  const out = batch.stdout;
  let offset = 0;
  while (offset < out.length) {
    const eol = out.indexOf(0x0a, offset);
    if (eol < 0) break;
    const [id, type, sizeText] = out.subarray(offset, eol).toString('latin1').split(' ');
    const size = Number(sizeText);
    const start = eol + 1;
    if (type === 'blob') scanContent(`${id.slice(0, 10)}@${paths.get(id)}`, out.subarray(start, start + size));
    offset = start + (Number.isFinite(size) ? size : 0) + 1;
  }
  return commits;
}

function scanMessage(file) {
  const text = readFileSync(file, 'utf8')
    .split(/\r?\n/)
    .filter((line) => !line.startsWith('#'))
    .join('\n');
  text.split('\n').forEach((line, i) => record(`commit message:${i + 1}`, line, false));

  // The project forbids trailers of any kind (see docs/guides/RULE0.md).
  const parsed = spawnSync('git', ['interpret-trailers', '--parse'], { input: text });
  const trailers = parsed.stdout?.toString('utf8').trim();
  if (trailers) {
    for (const line of trailers.split('\n')) failures.push(`commit message trailer not allowed: "${line}"`);
  }
  for (const line of text.split('\n')) {
    if (/^[A-Za-z][A-Za-z-]*-by:/i.test(line.trim())) {
      failures.push(`commit message attribution line not allowed: "${line.trim()}"`);
    }
  }
}

let summary = '';
if (has('--message')) {
  const file = valueOf('--message');
  if (!file) {
    console.error('error: --message needs a file path');
    process.exit(2);
  }
  scanMessage(file);
  summary = 'commit message';
} else if (has('--staged')) {
  summary = `${scanStaged()} staged file(s)`;
} else if (has('--history')) {
  summary = `${scanHistory()} commit(s) and every blob in history`;
} else if (has('--tree')) {
  summary = `${scanTree()} file(s) in the working tree`;
} else {
  console.error('usage: rule0-scan.mjs --staged | --tree | --history | --message <file> [--allow-missing-list]');
  process.exit(2);
}

if (tolerated.length > 0) {
  console.warn(`Rule 0: ${tolerated.length} hit(s) inside lockfiles (tolerated, review them):`);
  for (const line of [...new Set(tolerated)].slice(0, 50)) console.warn(`  ${line}`);
}
if (failures.length > 0) {
  console.error(`Rule 0 FAILED for ${summary}: ${failures.length} hit(s)`);
  for (const line of [...new Set(failures)].slice(0, 200)) console.error(`  ${line}`);
  process.exit(1);
}
console.log(`Rule 0 clean: ${summary}.`);
