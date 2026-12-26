// Builds www/index.html from index.template.html.
//
// The combined page reuses whole sections of the standalone CAM and
// Dataflow pages, so they live once, in www-cam/index.html and
// www-dataflow/index.html, between
//   <!-- region:NAME ... -->  and  <!-- endregion:NAME -->
// lines. Each `<!-- include:FILE#NAME -->` line of the template (FILE
// relative to this directory) is replaced by the lines of that region.
//
// Usage: node compose-html.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const INCLUDE = /^\s*<!-- include:([^#\s]+)#([\w-]+) -->\s*$/;

/** Lines strictly between the region's start and end marker lines. */
export function region(source, name, file = '<source>') {
  const lines = source.split('\n');
  const start = lines.findIndex((l) => l.trim().startsWith(`<!-- region:${name} `)
    || l.trim() === `<!-- region:${name} -->`);
  const end = lines.findIndex((l) => l.trim() === `<!-- endregion:${name} -->`);
  if (start < 0 || end < 0 || end < start) {
    throw new Error(`region "${name}" not found (or unterminated) in ${file}`);
  }
  return lines.slice(start + 1, end);
}

/** Expand every include line of `template`; `read(file)` returns a file's text. */
export function compose(template, read) {
  const cache = new Map();
  return template
    .split('\n')
    .flatMap((line) => {
      const m = INCLUDE.exec(line);
      if (!m) return [line];
      const [, file, name] = m;
      if (!cache.has(file)) cache.set(file, read(file));
      return region(cache.get(file), name, file);
    })
    .join('\n');
}

const TEMPLATE = join(here, 'index.template.html');
const OUTPUT = join(here, 'index.html');
// Included pages must live in this repository.
const ROOT = resolve(here, '..');

/** Read an include target given relative to the template's directory. */
export function readInclude(file) {
  const path = resolve(here, file);
  const rel = relative(ROOT, path);
  if (rel.startsWith('..') || isAbsolute(rel)) {
    throw new Error(`include ${file} is outside the repository`);
  }
  return readFileSync(path, 'utf8');
}

function main() {
  writeFileSync(OUTPUT, compose(readFileSync(TEMPLATE, 'utf8'), readInclude));
  console.log(`compose-html: wrote ${OUTPUT}`);
}

if (resolve(process.argv[1] ?? '') === fileURLToPath(import.meta.url)) {
  main();
}
