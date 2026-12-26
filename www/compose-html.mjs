// Builds www/index.html from index.template.html.
//
// The combined page reuses whole sections of the standalone CAM and
// Dataflow pages, so they live once, in www-cam/index.html and
// www-dataflow/index.html, between
//   <!-- region:NAME ... -->  and  <!-- endregion:NAME -->
// lines. Each `<!-- include:FILE#NAME -->` line of the template (FILE
// relative to this directory) is replaced by the lines of that region.
//
// Usage: node compose-html.mjs [template] [output]
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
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

function main() {
  const template = resolve(here, process.argv[2] ?? 'index.template.html');
  const output = resolve(here, process.argv[3] ?? 'index.html');
  const html = compose(readFileSync(template, 'utf8'), (file) =>
    readFileSync(join(dirname(template), file), 'utf8'));
  writeFileSync(output, html);
  console.log(`compose-html: wrote ${output}`);
}

if (resolve(process.argv[1] ?? '') === fileURLToPath(import.meta.url)) {
  main();
}
