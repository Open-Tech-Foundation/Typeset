// Dev-only: writes crates/otf-typeset/tests/fixtures/lucide.json, every
// icon of the pinned lucide-static release as a Typeset `svg` node, the way
// Lucide's own React components render them (24 × 24, viewBox 0 0 24 24,
// no fill, a 2-unit currentColor stroke with round caps and joins).
// Lucide is ISC-licensed; its licence goes alongside the fixture.

import { readFileSync, writeFileSync, copyFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const require = createRequire(import.meta.url);
const here = dirname(fileURLToPath(import.meta.url));
const pkg = dirname(require.resolve('lucide-static/package.json'));
const version = JSON.parse(readFileSync(join(pkg, 'package.json'), 'utf8')).version;
const nodes = JSON.parse(readFileSync(join(pkg, 'icon-nodes.json'), 'utf8'));
const out = join(here, '../../crates/otf-typeset/tests/fixtures');

const NUMBERS = new Set(['x', 'y', 'width', 'height', 'rx', 'ry', 'cx', 'cy', 'r', 'x1', 'y1', 'x2', 'y2']);

function shape([tag, attrs]) {
  const node = { type: tag };
  for (const [key, value] of Object.entries(attrs)) {
    if (key === 'key') continue;
    if (NUMBERS.has(key)) node[key] = Number(value);
    else node[key] = value;
  }
  return node;
}

const icons = {};
for (const name of Object.keys(nodes).sort()) {
  icons[name] = {
    type: 'svg',
    width: 24,
    height: 24,
    viewBox: '0 0 24 24',
    fill: 'none',
    stroke: 'currentColor',
    strokeWidth: 2,
    strokeLinecap: 'round',
    strokeLinejoin: 'round',
    children: nodes[name].map(shape),
  };
}

const lines = Object.entries(icons).map(([name, icon]) => `  ${JSON.stringify(name)}: ${JSON.stringify(icon)}`);
writeFileSync(
  join(out, 'lucide.json'),
  `{\n  "version": ${JSON.stringify(version)},\n  "icons": {\n${lines.map((l) => '  ' + l).join(',\n')}\n  }\n}\n`,
);
copyFileSync(join(pkg, 'LICENSE'), join(out, 'LUCIDE-LICENSE'));
console.log(`lucide-static ${version}: ${lines.length} icons`);
