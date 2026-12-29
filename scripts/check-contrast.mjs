// Fails when a text colour is hard to read on a surface it is used on (WCAG AA, 4.5:1),
// or when a component contains a raw colour instead of a token.
//
//   node scripts/check-contrast.mjs            check, print failures
//   node scripts/check-contrast.mjs --all      also print every passing pair
import { readFileSync, readdirSync } from 'node:fs';
import { dirname, join, relative } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const tokensFile = join(root, 'app/src/lib/design/tokens.css');
const MINIMUM = 4.5;

// Every text colour with every surface it may sit on. Add a row when a new pair is used.
const SURFACES = ['--bg-0', '--bg-1', '--bg-2', '--bg-3'];
const PAIRS = [
  ...['--text-0', '--text-1', '--text-2', '--accent-text', '--ok', '--warn', '--danger', '--info']
    .flatMap((text) => SURFACES.map((surface) => [text, surface])),
  ['--on-accent', '--accent'],
  ['--on-accent', '--accent-hover'],
  ['--on-status', '--ok'],
  ['--on-status', '--warn'],
  ['--on-status', '--danger'],
  ['--on-status', '--info'],
  ['--ok', '--ok-soft'],
  ['--warn', '--warn-soft'],
  ['--danger', '--danger-soft'],
  ['--danger', '--danger-soft-hover'],
  ['--info', '--info-soft'],
  ['--accent-text', '--accent-soft'],
  // Terminal colours on the terminal background. ANSI black is a background colour by design.
  ...['red', 'green', 'yellow', 'blue', 'magenta', 'cyan', 'white']
    .flatMap((name) => [[`--ansi-${name}`, '--bg-0'], [`--ansi-bright-${name}`, '--bg-0']]),
  ['--ansi-bright-black', '--bg-0'],
];

const css = readFileSync(tokensFile, 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const raw = new Map([...css.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]));

/** Resolves a token to [r, g, b]. Understands hex, var() and color-mix(in srgb, A n%, B). */
function resolve(value, seen = new Set()) {
  const reference = /^(?:var\()?(--[\w-]+)\)?$/.exec(value);
  if (reference) {
    const name = reference[1];
    if (seen.has(name)) throw new Error(`token ${name} refers to itself`);
    if (!raw.has(name)) throw new Error(`token ${name} is not defined`);
    return resolve(raw.get(name), new Set([...seen, name]));
  }
  const hex = /^#([0-9a-f]{6})$/i.exec(value);
  if (hex) return [0, 2, 4].map((i) => Number.parseInt(hex[1].slice(i, i + 2), 16));
  const mix = /^color-mix\(in srgb, (.+) (\d+)%, (.+)\)$/.exec(value);
  if (mix) {
    const share = Number(mix[2]) / 100;
    const [a, b] = [resolve(mix[1], seen), resolve(mix[3], seen)];
    return a.map((channel, i) => channel * share + b[i] * (1 - share));
  }
  throw new Error(`cannot read the colour "${value}"`);
}

function luminance(rgb) {
  const [r, g, b] = rgb.map((channel) => {
    const c = channel / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

function contrast(a, b) {
  const [light, dark] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (light + 0.05) / (dark + 0.05);
}

const problems = [];
for (const [text, surface] of PAIRS) {
  const ratio = contrast(resolve(text), resolve(surface));
  const line = `${ratio.toFixed(2)}:1  ${text} on ${surface}`;
  if (ratio < MINIMUM) problems.push(`${line} (needs ${MINIMUM}:1)`);
  else if (process.argv.includes('--all')) console.log(line);
}

const RAW_COLOUR = /#[0-9a-f]{3,8}\b|\b(?:rgba?|hsla?|oklch|oklab|lab|lch)\(/i;
for (const entry of readdirSync(join(root, 'app/src'), { recursive: true, withFileTypes: true })) {
  if (!entry.isFile() || !/\.(svelte|css)$/.test(entry.name)) continue;
  const file = join(entry.parentPath, entry.name);
  if (file === tokensFile) continue;
  const text = readFileSync(file, 'utf8');
  const start = entry.name.endsWith('.svelte') ? text.indexOf('<style') : 0;
  if (start < 0) continue;
  const offset = text.slice(0, start).split('\n').length;
  text.slice(start).replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, ' ')).split('\n').forEach((line, i) => {
    if (RAW_COLOUR.test(line)) problems.push(`raw colour in ${relative(root, file)}:${offset + i}: ${line.trim()}`);
  });
}

if (problems.length > 0) {
  console.error(`Contrast check failed:\n  ${problems.join('\n  ')}`);
  process.exit(1);
}
console.log(`Contrast check passed: ${PAIRS.length} pairs at ${MINIMUM}:1 or better, no raw colours in components.`);
