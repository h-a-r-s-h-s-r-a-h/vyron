#!/usr/bin/env node
// Rewrites a PNG keeping only the chunks needed to draw it. Pixel data (IDAT)
// is copied byte for byte, so the picture is unchanged; text, provenance and
// other ancillary metadata chunks are dropped.
//
// Usage: node scripts/brand/strip-png-metadata.mjs <input.png> <output.png>
//
// See docs/guides/BRAND.md.

import { readFileSync, writeFileSync } from 'node:fs';

const KEEP = new Set(['IHDR', 'PLTE', 'tRNS', 'gAMA', 'cHRM', 'sRGB', 'sBIT', 'bKGD', 'pHYs', 'IDAT', 'IEND']);
const SIGNATURE = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);

const [input, output] = process.argv.slice(2);
if (!input || !output) {
  console.error('usage: strip-png-metadata.mjs <input.png> <output.png>');
  process.exit(2);
}

const data = readFileSync(input);
if (!data.subarray(0, 8).equals(SIGNATURE)) {
  console.error(`error: ${input} is not a PNG file`);
  process.exit(1);
}

const kept = [SIGNATURE];
const dropped = [];
let offset = 8;
while (offset < data.length) {
  const length = data.readUInt32BE(offset);
  const type = data.toString('latin1', offset + 4, offset + 8);
  const end = offset + 12 + length;
  if (KEEP.has(type)) kept.push(data.subarray(offset, end));
  else dropped.push(`${type} (${length} bytes)`);
  offset = end;
}

writeFileSync(output, Buffer.concat(kept));
console.log(dropped.length ? `Dropped: ${dropped.join(', ')}` : 'Nothing to drop.');
