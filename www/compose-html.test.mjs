import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { compose, readInclude, region } from './compose-html.mjs';

const here = dirname(fileURLToPath(import.meta.url));
const readRel = (file) => readFileSync(join(here, file), 'utf8');

describe('region', () => {
  const src = [
    'before',
    '  <!-- region:a (note) -->',
    '  <p>one</p>',
    '  <p>two</p>',
    '  <!-- endregion:a -->',
    '<!-- region:b -->',
    '<!-- endregion:b -->',
  ].join('\n');

  it('returns the lines between the markers', () => {
    expect(region(src, 'a')).toEqual(['  <p>one</p>', '  <p>two</p>']);
  });

  it('allows an empty region', () => {
    expect(region(src, 'b')).toEqual([]);
  });

  it('rejects a missing region', () => {
    expect(() => region(src, 'c', 'x.html')).toThrow('region "c" not found (or unterminated) in x.html');
  });

  it('rejects a region that is never closed', () => {
    expect(() => region('<!-- region:d -->\n<p></p>', 'd')).toThrow('region "d"');
  });

  it('does not take a region whose name only starts the same', () => {
    expect(() => region('<!-- region:ab -->\n<!-- endregion:ab -->', 'a')).toThrow('region "a"');
  });
});

describe('compose', () => {
  it('replaces include lines and keeps everything else', () => {
    const files = { 'p.html': '<!-- region:r -->\nX\nY\n<!-- endregion:r -->' };
    const out = compose('top\n  <!-- include:p.html#r -->\nbottom', (f) => files[f]);
    expect(out).toBe('top\nX\nY\nbottom');
  });

  it('reads each source file once', () => {
    let reads = 0;
    const read = () => {
      reads += 1;
      return '<!-- region:r -->\nX\n<!-- endregion:r -->\n<!-- region:s -->\nZ\n<!-- endregion:s -->';
    };
    expect(compose('<!-- include:p.html#r -->\n<!-- include:p.html#s -->', read)).toBe('X\nZ');
    expect(reads).toBe(1);
  });

  it('builds the combined page from the real template', () => {
    const html = compose(readRel('index.template.html'), readInclude);
    expect(html).not.toMatch(/<!-- (include|region|endregion):/);
    for (const id of ['cam-sidebar-content', 'dataflow-sidebar-content', 'panel-sidebar-content',
      'df-board-name', 'sketch-canvas-wrap', 'df-plot-canvas']) {
      expect(html).toContain(`id="${id}"`);
    }
    expect(html.trimStart().startsWith('<!DOCTYPE html>')).toBe(true);
  });
});

describe('readInclude', () => {
  it('reads pages inside the repository', () => {
    expect(readInclude('../www-cam/index.html')).toContain('<!-- region:cam-sidebar');
  });

  it('refuses paths outside the repository', () => {
    expect(() => readInclude('../../etc/passwd')).toThrow('outside the repository');
  });
});
