// Renders the golden documents in Chrome as the HTML a browser template
// would be: the same tree, styled by the pinned Tailwind (scripts/tailwind),
// in the tests' font. `html_documents` in tests/golden.rs writes the trees;
// `html_rasters_match_the_goldens` compares the screenshots.
//
//   node render.mjs <directory of name.json files> <output directory>
//
// With `--hits` it asks Chrome instead which element is at each point of a
// grid (`document.elementFromPoint`), for `chrome_finds_the_same_elements` in
// tests/hits.rs: name.json has the index of the element, in document order,
// for each point, row by row from half the step, and -1 for none.
import { execFile } from 'node:child_process';
import { mkdtemp, readFile, readdir, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { promisify } from 'node:util';

const here = dirname(fileURLToPath(import.meta.url));
const tailwind = resolve(here, '../tailwind');
const { compile } = await import(
  pathToFileURL(join(tailwind, 'node_modules/@tailwindcss/node/dist/index.mjs')).href
);
const hits = process.argv.includes('--hits');
const [input, output] = process.argv.slice(2).filter((p) => p !== '--hits').map((p) => resolve(p));
// CSS px between two points of the grid.
const STEP = 4;
const chrome = process.env.CHROME;
const run = promisify(execFile);

const font = await readFile(resolve(here, '../../crates/otf-typeset/tests/fonts/Cantarell-VF.otf'));
const VOID = new Set(['img', 'br', 'hr', 'col']);
// CSS properties whose bare numbers are not lengths.
const UNITLESS = new Set([
  'fontWeight', 'lineHeight', 'opacity', 'flexGrow', 'flexShrink', 'flex', 'zIndex', 'orphans',
  'widows', 'order', 'scale',
]);
const ATTRIBUTES = {
  className: 'class', id: 'id', dir: 'dir', lang: 'lang', href: 'href', alt: 'alt',
  colSpan: 'colspan', colspan: 'colspan', rowSpan: 'rowspan', rowspan: 'rowspan', scope: 'scope',
};
const escape = (s) =>
  String(s).replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const kebab = (s) => s.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`);

// A mask names its image by key.
const urls = (css, images) =>
  Object.entries(images).reduce((t, [key, data]) => t.replaceAll(`url(${key})`, `url(${data})`), css);

// `count` numbers the elements as Typeset does; an svg's shapes have none.
function html(node, images, classes, count, svg = false) {
  if (node.type === '#text') return escape(node.text);
  const index = svg ? undefined : count.n++;
  if (node.type === 'PageNumber' || node.type === 'PageCount') return '1';
  let out = `<${node.type}`;
  if (index !== undefined) out += ` data-n="${index}"`;
  for (const [key, value] of Object.entries(node)) {
    if (['type', 'children', 'style', 'src'].includes(key)) continue;
    if (key === 'className') for (const c of value.split(/\s+/)) classes.add(c);
    const name = ATTRIBUTES[key] ?? (svg || node.type === 'svg' ? (key === 'viewBox' ? key : kebab(key)) : key);
    out += ` ${name}="${escape(value)}"`;
  }
  if (node.src) out += ` src="${images[node.src] ?? ''}"`;
  if (node.style) {
    const css = Object.entries(node.style).map(([key, value]) => {
      const text = typeof value === 'number' && !UNITLESS.has(key) ? `${value}px` : value;
      return `${kebab(key)}: ${text}`;
    });
    out += ` style="${escape(urls(css.join('; '), images))}"`;
  }
  out += '>';
  if (VOID.has(node.type)) return out;
  const inner = (node.children ?? []).map((c) => html(c, images, classes, count, svg || node.type === 'svg'));
  return `${out}${inner.join('')}</${node.type}>`;
}

async function page({ tree, width, height, base, dark, images }) {
  const classes = new Set();
  const body = html(tree, images, classes, { n: 0 });
  const source = [
    '@layer theme, base, components, utilities;',
    '@import "tailwindcss/theme" layer(theme);',
    base === 'tailwind' ? '@import "tailwindcss/preflight" layer(base);' : '',
    '@import "tailwindcss/utilities" layer(utilities);',
    '@custom-variant dark (&:where(.dark, .dark *));',
    '@theme { --font-sans: Cantarell; --font-serif: Cantarell; --font-mono: Cantarell; }',
  ].join('\n');
  const compiled = await compile(source, { base: tailwind, onDependency() {} });
  const css = urls(compiled.build([...classes]), images);
  return `<!doctype html><html${dark ? ' class="dark"' : ''}><meta charset="utf-8"><style>
@font-face { font-family: Cantarell; font-weight: 100 900; src: url(data:font/otf;base64,${font.toString('base64')}); }
${css}
html, body { margin: 0; width: ${width}px; height: ${height}px; overflow: hidden; background: white; }
html { font-family: Cantarell; }
</style><body>${body}</body></html>`;
}

// Has the page write what is at each point into itself, once its font is in.
const probe = ({ width, height }) => `<script>
addEventListener('load', async () => {
  await document.fonts.ready;
  // Typeset's root keeps its children's margins, as an <html> does.
  const root = document.body.firstElementChild;
  if (getComputedStyle(root).display === 'block') root.style.display = 'flow-root';
  const found = [];
  for (let y = ${STEP / 2}; y < ${height}; y += ${STEP})
    for (let x = ${STEP / 2}; x < ${width}; x += ${STEP})
      found.push(+(document.elementFromPoint(x, y)?.closest('[data-n]')?.dataset.n ?? -1));
  const view = [innerWidth, innerHeight];
  document.body.innerHTML = '<pre>HITS' + JSON.stringify({ step: ${STEP}, view, found }) + 'HITS</pre>';
});
</script>`;

const work = await mkdtemp(join(tmpdir(), 'otf-chrome-'));
try {
  const names = (await readdir(input)).filter((f) => f.endsWith('.json')).map((f) => f.slice(0, -5));
  const queue = [...names];
  const worker = async (id) => {
    for (let name = queue.shift(); name; name = queue.shift()) {
      const document = JSON.parse(await readFile(join(input, `${name}.json`), 'utf8'));
      const file = join(output, `${name}.html`);
      const content = await page(document);
      await writeFile(file, hits ? content.replace('</body>', `${probe(document)}</body>`) : content);
      // elementFromPoint sees the window only, whose own bars take some of it.
      const height = Math.ceil(document.height) + (hits ? 200 : 0);
      const { stdout } = await run(chrome, [
        '--headless=new', '--disable-gpu', '--no-sandbox', '--hide-scrollbars',
        `--user-data-dir=${join(work, String(id))}`, '--force-device-scale-factor=1',
        `--window-size=${Math.ceil(document.width)},${height}`,
        ...(hits
          ? ['--virtual-time-budget=10000', '--dump-dom']
          : [`--screenshot=${join(output, `${name}.png`)}`]),
        pathToFileURL(file).href,
      ], { maxBuffer: 1 << 28 });
      if (!hits) continue;
      const found = JSON.parse(stdout.split('HITS')[1] ?? 'null');
      if (!found) throw new Error(`${name}: Chrome gave no elements`);
      if (found.view[0] < document.width || found.view[1] < document.height) {
        throw new Error(`${name}: Chrome's window is ${found.view.join(' × ')}`);
      }
      await writeFile(join(output, `${name}.json`), JSON.stringify(found));
    }
  };
  await Promise.all([0, 1, 2, 3].map(worker));
  console.log(`${names.length} documents ${hits ? 'probed' : 'rendered'} by Chrome`);
} finally {
  await rm(work, { recursive: true, force: true });
}
