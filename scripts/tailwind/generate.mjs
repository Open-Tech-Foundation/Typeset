// Generates, from the pinned Tailwind CSS release:
//
//   crates/otf-typeset-style/src/generated.rs
//       the default theme (Tailwind's `@theme default` variables that Typeset
//       uses), Tailwind's property order and the variant bits, which together
//       decide which of two conflicting classes wins.
//
//   crates/otf-typeset-style/tests/fixtures/tailwind.json
//       for every supported class (and some sets of classes), the CSS Tailwind
//       generates for it, resolved the way a browser resolves it: custom
//       properties substituted (with their `@property` initial values),
//       `calc()` evaluated, `rem` in px, logical properties made physical for
//       left-to-right text and shorthands expanded to longhands. Also the sort
//       key Tailwind gives each class, and classes Typeset must refuse.
//
// Dev-only: neither Node nor Tailwind is needed to build or run Typeset.
//
//   cd scripts/tailwind && npm ci && node generate.mjs     (tsr tailwind)

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { __unstable__loadDesignSystem } from '@tailwindcss/node';

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, '../..');
const require = createRequire(import.meta.url);
const twDir = path.dirname(require.resolve('tailwindcss/package.json'));
const VERSION = JSON.parse(fs.readFileSync(path.join(twDir, 'package.json'), 'utf8')).version;
if (VERSION !== '4.3.5') throw new Error(`expected tailwindcss 4.3.5, found ${VERSION}`);

const ds = await __unstable__loadDesignSystem(
  '@import "tailwindcss/theme.css" theme(inline); @import "tailwindcss/utilities.css";',
  { base: here },
);

// ---- Theme ----------------------------------------------------------------

/** The variables of theme.css's `@theme default` block, in order. */
function themeVariables() {
  const css = fs.readFileSync(path.join(twDir, 'theme.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
  const start = css.indexOf('@theme default {');
  if (start < 0) throw new Error('no @theme default block');
  let depth = 0;
  let body = '';
  for (let i = css.indexOf('{', start); i < css.length; i++) {
    const c = css[i];
    if (c === '{') { depth++; if (depth === 1) continue; }
    if (c === '}') { depth--; if (depth === 0) break; }
    if (depth === 1) body += c;
  }
  const vars = [];
  for (const decl of body.split(';')) {
    const m = decl.match(/^\s*(--[a-z0-9-]+)\s*:\s*([\s\S]*?)\s*$/);
    if (m) vars.push([m[1], m[2].replace(/\s+/g, ' ')]);
  }
  return vars;
}

// The namespaces Typeset's utilities read.
const THEME_NAMESPACES = [
  /^--spacing$/, /^--color-/, /^--text-(?!shadow-)/, /^--font-(sans|serif|mono)$/, /^--font-weight-/,
  /^--leading-/, /^--tracking-/, /^--radius-/, /^--breakpoint-/, /^--container-/,
  /^--default-(font|mono-font)-family$/,
];


// ---- Property order and variants -------------------------------------------

/** Tailwind's property order: the list its class sorting indexes into. */
function propertyOrder() {
  const lib = fs.readFileSync(path.join(twDir, 'dist/lib.mjs'), 'utf8');
  const m = lib.match(/=\["container-type","pointer-events",[^\]]*\]/);
  if (!m) throw new Error('property order list not found in tailwindcss/dist/lib.mjs');
  return JSON.parse(m[0].slice(1));
}
const PROPERTY_ORDER = propertyOrder();

const VARIANTS = ['sm', 'md', 'lg', 'xl', '2xl', 'print', 'dark', 'rtl', 'ltr'];
// The order map only holds variants Tailwind has parsed, so parse them all
// first; their relative order is what sorting uses.
for (const v of VARIANTS) ds.parseCandidate(`${v}:p-0`);
const variantOrder = new Map();
for (const [variant, index] of ds.getVariantOrder()) {
  if (VARIANTS.includes(variant.root)) variantOrder.set(variant.root, index);
}
for (const v of VARIANTS) if (!variantOrder.has(v)) throw new Error(`no variant order for ${v}`);

// ---- Supported classes -------------------------------------------------------

const COLOR = '(?:(?:red|orange|amber|yellow|lime|green|emerald|teal|cyan|sky|blue|indigo|violet|purple|fuchsia|pink|rose|slate|gray|zinc|neutral|stone|taupe|mauve|mist|olive)-(?:50|[1-9]00|950)|black|white|transparent|current|inherit)';
const SPACING = '(?:\\d+(?:\\.\\d+)?|px)';
// One pattern per family in docs/PLAN.md §4, matched against the class
// without its variants. Every class Tailwind lists that one of these matches
// is in the fixture, so the Rust table must handle all of them.
const SUPPORTED = [
  // Layout
  /^(block|flex|grid|inline|inline-block|hidden|list-item)$/,
  /^box-(border|content)$/,
  /^list-(none|disc|decimal|outside)$/,
  /^table(-header-group|-row-group|-footer-group|-row|-cell)?$/,
  /^(static|relative|absolute|fixed)$/,
  new RegExp(`^-?(inset|inset-x|inset-y|top|right|bottom|left)-(${SPACING}|auto|full|\\d+/\\d+)$`),
  /^overflow-(hidden|visible)$/,
  // Box
  new RegExp(`^(w|h|size|min-w|min-h|max-w|max-h)-(${SPACING}|auto|full|screen|min|max|fit|none|\\d+/\\d+|3xs|2xs|xs|sm|md|lg|xl|[2-7]xl)$`),
  new RegExp(`^(p|px|py|pt|pr|pb|pl|ps|pe)-${SPACING}$`),
  new RegExp(`^-?(m|mx|my|mt|mr|mb|ml|ms|me)-(${SPACING}|auto)$`),
  new RegExp(`^(gap|gap-x|gap-y)-${SPACING}$`),
  new RegExp(`^-?(space-x|space-y)-${SPACING}$`),
  /^border(-[xytrblse])?(-(0|2|4|8))?$/,
  new RegExp(`^border(-[xytrblse])?-${COLOR}$`),
  /^border-(solid|dashed|dotted|double|none)$/,
  /^rounded(-(t|r|b|l|tl|tr|br|bl|s|e|ss|se|es|ee))?(-(none|xs|sm|md|lg|xl|2xl|3xl|4xl|full))?$/,
  /^divide-(x|y)(-(0|2|4|8))?$/,
  new RegExp(`^divide-${COLOR}$`),
  /^divide-(solid|dashed|dotted|double|none)$/,
  // Flex and grid
  /^flex-(row|row-reverse|col|col-reverse|wrap|wrap-reverse|nowrap|1|auto|initial|none)$/,
  /^(grow|shrink)(-0)?$/,
  new RegExp(`^basis-(${SPACING}|auto|full|\\d+/\\d+|3xs|2xs|xs|sm|md|lg|xl|[2-7]xl)$`),
  /^justify-(start|end|center|between|around|evenly|stretch|normal)$/,
  /^items-(start|end|center|baseline|stretch)$/,
  /^self-(auto|start|end|center|stretch|baseline)$/,
  /^content-(start|end|center|between|around|evenly|stretch|normal)$/,
  /^grid-cols-(\d+|none)$/,
  /^(col|row)-span-(\d+|full)$/,
  /^grid-rows-(\d+|none)$/,
  // Text
  /^font-(sans|serif|mono)$/,
  /^font-(thin|extralight|light|normal|medium|semibold|bold|extrabold|black)$/,
  /^(italic|not-italic)$/,
  /^text-(xs|sm|base|lg|xl|[2-9]xl)$/,
  new RegExp(`^text-${COLOR}$`),
  /^text-(left|center|right|justify|start|end)$/,
  /^leading-(none|tight|snug|normal|relaxed|loose|\d+(\.\d+)?|px)$/,
  /^-?tracking-(tighter|tight|normal|wide|wider|widest)$/,
  /^(underline|line-through|no-underline)$/,
  /^decoration-(solid|double|dotted|dashed|wavy|auto|from-font|\d+)$/,
  new RegExp(`^decoration-${COLOR}$`),
  /^border-(collapse|separate)$/,
  /^table-(auto|fixed)$/,
  new RegExp(`^border-spacing(-[xy])?-${SPACING}$`),
  /^fill-none$/,
  new RegExp(`^fill-${COLOR}$`),
  /^stroke-(none|\d+)$/,
  new RegExp(`^stroke-${COLOR}$`),
  /^(uppercase|lowercase|capitalize|normal-case)$/,
  /^truncate$/,
  /^line-clamp-(\d+|none)$/,
  /^whitespace-(normal|nowrap|pre|pre-line|pre-wrap|break-spaces)$/,
  /^align-(baseline|top|middle|bottom|text-top|text-bottom|sub|super)$/,
  /^break-(normal|words|all|keep)$/,
  // Paint
  new RegExp(`^bg-${COLOR}$`),
  /^bg-linear-to-(t|tr|r|br|b|bl|l|tl)$/,
  /^bg-radial$/,
  new RegExp(`^(from|via|to)-(${COLOR}|\\d+%)$`),
  /^opacity-\d+$/,
  /^-?z-(\d+|auto)$/,
  /^-?rotate-\d+$/,
  /^scale-(x-|y-)?\d+$/,
  new RegExp(`^-?translate-(x|y)-(${SPACING}|full|\\d+/\\d+)$`),
  /^mix-blend-(normal|multiply|screen|overlay|darken|lighten|color-dodge|color-burn|hard-light|soft-light|difference|exclusion|hue|saturation|color|luminosity)$/,
  /^object-(contain|cover)$/,
  // Print
  /^break-(before|after)-(auto|avoid|page|all|avoid-page|left|right|column)$/,
  /^break-inside-(auto|avoid|avoid-page|avoid-column)$/,
  /^box-decoration-slice$/,
];

// Classes beyond Tailwind's suggestion list: arbitrary values, modifiers,
// any multiple of the spacing step, negatives, variants.
const EXTRA = [
  // Bare `rounded*` compile (to 0.25rem) but are missing from the class list.
  'rounded', 'rounded-t', 'rounded-r', 'rounded-b', 'rounded-l', 'rounded-s', 'rounded-e',
  'rounded-tl', 'rounded-tr', 'rounded-br', 'rounded-bl', 'rounded-ss', 'rounded-se', 'rounded-es', 'rounded-ee',
  'p-13', 'p-2.75', 'm-0.25', 'gap-17', '-mt-2', '-mx-0.5', '-top-3', 'left-1/2', '-inset-x-px',
  'w-[120px]', 'w-[3.5rem]', 'w-[50%]', 'h-[2in]', 'min-h-[0]', 'size-[18px]',
  'p-[3px]', 'mt-[1.5em]', 'gap-[7px]', 'inset-[5px]', 'basis-[30%]', 'translate-x-[10px]',
  'text-[13px]', 'text-[1.25rem]', 'text-[#0f766e]', 'bg-[#ff000080]', 'bg-[rgb(10_20_30)]',
  'border-[3px]', 'border-[#123456]', 'rounded-[6px]', 'leading-[1.3]', 'leading-[18px]',
  'border-spacing-[3px]', 'border-spacing-x-[0.5rem]', 'fill-[#123456]', 'fill-red-500/50', 'stroke-[1.5]', 'stroke-[3px]', 'stroke-[#abcdef]', 'stroke-blue-600/25', 'decoration-[3px]', 'decoration-[0.1em]', 'decoration-[10%]', 'decoration-[#123456]',
  'decoration-red-500/50', 'z-15', '-z-10', 'z-[100]', '-z-[3]',
  'tracking-[0.1em]', 'align-[4px]', 'align-[-0.25em]', 'align-[10%]', 'opacity-[0.15]', 'rotate-[30deg]', 'grid-cols-[200px_1fr_auto]',
  'grid-rows-[auto_1fr]', 'col-span-[3]', 'row-span-[2]', 'line-clamp-[7]', 'font-[650]', 'text-green-600/20',
  'bg-red-500/[0.35]', 'border-blue-500/50', 'text-black/75', 'text-sm/6', 'text-lg/[1.75]',
  'bg-radial/srgb', 'bg-radial/oklab', 'bg-radial-[at_25%_25%]', 'bg-radial-[circle_at_center]',
  'bg-radial-[ellipse_at_top]', 'bg-radial-[closest-side]', 'bg-radial-[circle_40px_at_right_10px_bottom_20%]',
  'bg-radial-[60%_40%_at_left]', 'bg-radial-[farthest-side_at_top_left]', 'bg-radial-[closest-corner_circle]',
  'text-xs/tight', '-translate-x-1/2', '-rotate-12', 'scale-[1.7]', 'md:p-4', 'print:hidden',
  'lg:flex', 'sm:text-center', 'rtl:text-right', 'ltr:pl-4', 'md:rtl:pr-2', '2xl:w-1/2', 'xl:grid-cols-4', 'md:print:hidden',
  'dark:bg-black', 'dark:text-white', 'md:dark:p-4', 'dark:md:p-4', 'print:dark:hidden', 'dark:rtl:pr-2',
];

// Sets whose classes work together, resolved as one element.
const SETS = [
  'bg-linear-to-r from-red-500 to-blue-500',
  'bg-linear-to-br from-red-500 via-green-500 to-blue-500',
  'bg-linear-to-b from-red-500 from-10% via-green-500 via-30% to-blue-500 to-90%',
  'bg-linear-to-l from-white/0 to-black',
  'bg-radial from-red-500 to-blue-500',
  'bg-radial/srgb from-sky-400 via-white to-indigo-900',
  'bg-radial-[at_25%_25%] from-red-500 to-blue-500',
  'bg-radial-[at_25%_25%] from-white to-black',
  'bg-radial-[circle_at_top_left] from-[#ff0000] via-[rgb(0_255_0)] to-transparent',
  'bg-radial-[closest-side] from-amber-200 from-10% to-amber-700 to-90%',
  'bg-radial-[ellipse_at_bottom] from-white/50 to-black',
  'bg-linear-to-r bg-radial from-red-500 to-blue-500',
  'translate-x-2 translate-y-3', '-translate-y-1/2 translate-x-full',
  'scale-x-150 scale-y-50', 'rotate-45 scale-75',
  'text-sm leading-6', 'leading-6 text-sm', 'text-xl leading-none', 'tracking-wide text-2xl',
  'p-4 pt-0', 'pt-0 p-4', 'px-2 p-4', 'py-1 pt-3', 'm-4 mx-auto', 'inset-0 top-2',
  'border border-dashed', 'border-2 border-t-0', 'border-red-500 border-x-blue-500',
  'rounded-lg rounded-tl-none', 'divide-y divide-red-500', 'divide-x-2 divide-dashed',
  'space-y-4 space-x-2', 'flex-1 basis-1/2', 'grow shrink-0', 'w-4 size-8', 'block hidden',
  'truncate whitespace-normal', 'font-bold font-[350]', 'underline line-through',
  'opacity-50 md:opacity-100', 'p-2 md:p-4 lg:p-8',
  'dark:bg-black bg-white', 'md:p-2 dark:p-4', 'dark:p-4 print:p-6', 'md:dark:p-4 dark:p-2',
];

// Classes Tailwind generates that Typeset must refuse (docs/PLAN.md D4).
const UNSUPPORTED = [
  'float-left', 'shadow-md', 'shadow-red-500', 'blur-sm', 'inline-flex', 'inline-table',
  'table-caption', 'table-column', 'table-column-group',
  'sticky', 'overflow-scroll', 'hover:p-2', 'focus:underline', 'dark:hover:bg-black', 'group-hover:flex',
  'peer-checked:block', 'before:content-none', 'animate-spin', 'transition', 'cursor-pointer',
  'grid-flow-col', 'col-start-2', 'order-1', 'aspect-square', 'ring-2',
  'outline', 'bg-conic', 'bg-conic-90', 'bg-[url(x.png)]', 'container', 'columns-2',
  'text-shadow-sm', 'underline-offset-2', 'indent-4',
  'list-inside', 'list-image-none', 'list-[upper-roman]', 'select-none', 'skew-x-6', 'rotate-x-45', 'backdrop-blur', 'filter',
  'p-4!', 'w-dvh', 'h-lh', 'font-stretch-condensed', 'text-wrap', 'wrap-break-word',
  'justify-center-safe', 'max-w-[40ch]', 'w-[calc(100%-2rem)]', 'box-decoration-clone',
];

// ---- Resolving a class set ---------------------------------------------------

/** Initial values of the `@property` custom properties, collected as classes compile. */
const initials = new Map();

function cssOf(candidate) {
  const [css] = ds.candidatesToCss([candidate]);
  if (css === null) throw new Error(`Tailwind does not generate "${candidate}"`);
  for (const m of css.matchAll(/@property (--[\w-]+) \{([^}]*)\}/g)) {
    const init = m[2].match(/initial-value:\s*([^;]+);/);
    if (init) initials.set(m[1], init[1].trim());
  }
  return css;
}

/** The sort key Tailwind gives a candidate: its property positions and count. */
function sortKey(candidate) {
  const [parsed] = ds.parseCandidate(candidate);
  const nodes = ds.compileAstNodes(parsed, 1);
  if (nodes.length !== 1) throw new Error(`${candidate}: ${nodes.length} AST nodes`);
  const { order, count } = nodes[0].propertySort;
  return { order: order.map((i) => PROPERTY_ORDER[i]), count, variants: variantNames(parsed) };
}

function variantNames(parsed) {
  return parsed.variants.map((v) => v.root).sort();
}

/**
 * Declarations of one candidate's CSS as [target, property, value], target
 * "self" or "children". `@media` and `@supports` wrappers are taken as
 * applying: the page is as wide as the breakpoint, and we render like a
 * current browser.
 */
function declarations(css) {
  const out = [];
  const stack = [];
  const lines = css.replace(/\/\*[\s\S]*?\*\//g, '').split('\n');
  let pending = '';
  for (const raw of lines) {
    const line = (pending + raw).trim();
    if (line === '') continue;
    if (line.endsWith('{')) {
      pending = '';
      const head = line.slice(0, -1).trim();
      stack.push(head);
      continue;
    }
    if (line === '}') { stack.pop(); pending = ''; continue; }
    if (!line.endsWith(';')) { pending = line + ' '; continue; }
    pending = '';
    if (stack.some((h) => h.startsWith('@property'))) continue;
    const m = line.match(/^([-\w]+)\s*:\s*([\s\S]*);$/);
    if (!m) throw new Error(`cannot read declaration: ${line}`);
    const rule = stack.filter((h) => !h.startsWith('@')).pop() ?? '';
    const target = rule.includes('>') ? 'children' : 'self';
    out.push([target, m[1], m[2].trim()]);
  }
  return out;
}

/** Replaces each `var(--x, fallback)` in `value`; null if one cannot resolve. */
function substitute(value, custom, seen = new Set()) {
  let out = '';
  let i = 0;
  while (i < value.length) {
    const at = value.indexOf('var(', i);
    if (at < 0) { out += value.slice(i); break; }
    out += value.slice(i, at);
    let depth = 0;
    let end = at + 3;
    for (; end < value.length; end++) {
      if (value[end] === '(') depth++;
      if (value[end] === ')') { depth--; if (depth === 0) break; }
    }
    const inner = value.slice(at + 4, end);
    const comma = topLevelComma(inner);
    const name = (comma < 0 ? inner : inner.slice(0, comma)).trim();
    const fallback = comma < 0 ? null : inner.slice(comma + 1).trim();
    let resolved = null;
    if (custom.has(name) && !seen.has(name)) {
      resolved = substitute(custom.get(name), custom, new Set([...seen, name]));
    }
    if (resolved === null && fallback !== null) resolved = substitute(fallback, custom, seen);
    if (resolved === null) return null;
    out += resolved;
    i = end + 1;
  }
  return out;
}

function topLevelComma(text) {
  let depth = 0;
  for (let i = 0; i < text.length; i++) {
    if (text[i] === '(') depth++;
    else if (text[i] === ')') depth--;
    else if (text[i] === ',' && depth === 0) return i;
  }
  return -1;
}

/**
 * Evaluates every `calc()`; lengths come out in px. `calc(infinity * 1px)`,
 * Tailwind's "as round as it gets", stays as written.
 */
function evaluateCalcs(value) {
  const INFINITE = 'calc(infinity * 1px)';
  const parts = value.split(INFINITE);
  if (parts.length > 1) return parts.map(evaluateCalcs).join(INFINITE);
  for (;;) {
    const at = value.lastIndexOf('calc(');
    if (at < 0) return value;
    let depth = 0;
    let end = at + 4;
    for (; end < value.length; end++) {
      if (value[end] === '(') depth++;
      if (value[end] === ')') { depth--; if (depth === 0) break; }
    }
    const result = evaluate(value.slice(at + 5, end));
    value = value.slice(0, at) + result + value.slice(end + 1);
  }
}

function evaluate(expr) {
  const tokens = expr.match(/-?\d*\.?\d+(?:e[+-]?\d+)?(?:[a-z%]+)?|[-+*/()]/gi);
  if (!tokens || tokens.join('').replace(/\s/g, '') !== expr.replace(/\s/g, '')) {
    throw new Error(`cannot evaluate calc(${expr})`);
  }
  let pos = 0;
  const num = (t) => {
    const m = t.match(/^(-?\d*\.?\d+(?:e[+-]?\d+)?)([a-z%]*)$/i);
    let n = Number(m[1]);
    let unit = m[2];
    if (unit === 'rem') { n *= 16; unit = 'px'; }
    return { n, unit };
  };
  const factor = () => {
    const t = tokens[pos++];
    if (t === '(') { const v = sum(); pos++; return v; }
    if (t === '-') { const v = factor(); return { n: -v.n, unit: v.unit }; }
    return num(t);
  };
  const product = () => {
    let v = factor();
    while (tokens[pos] === '*' || tokens[pos] === '/') {
      const op = tokens[pos++];
      const r = factor();
      if (op === '*') {
        if (v.unit && r.unit) throw new Error(`calc(${expr}): unit times unit`);
        v = { n: v.n * r.n, unit: v.unit || r.unit };
      } else {
        if (r.unit) throw new Error(`calc(${expr}): divide by a unit`);
        v = { n: v.n / r.n, unit: v.unit };
      }
    }
    return v;
  };
  const sum = () => {
    let v = product();
    while (tokens[pos] === '+' || tokens[pos] === '-') {
      const op = tokens[pos++];
      const r = product();
      if (v.unit !== r.unit && v.n !== 0 && r.n !== 0) throw new Error(`calc(${expr}): mixed units`);
      const unit = v.n === 0 ? r.unit : v.unit;
      v = { n: op === '+' ? v.n + r.n : v.n - r.n, unit };
    }
    return v;
  };
  const v = sum();
  return fmt(v.n) + v.unit;
}

function fmt(n) {
  const r = Number(n.toPrecision(10));
  return Object.is(r, -0) ? '0' : String(r);
}

/** `rem` in px, outside strings. */
function remToPx(value) {
  return value.replace(/(^|[\s(,/])(-?\d*\.?\d+)rem\b/g, (_, pre, n) => `${pre}${fmt(Number(n) * 16)}px`);
}

const SIDES = ['top', 'right', 'bottom', 'left'];
const CORNERS = ['top-left', 'top-right', 'bottom-right', 'bottom-left'];

/** Splits a value on top-level whitespace. */
function words(value) {
  const out = [];
  let depth = 0;
  let cur = '';
  for (const c of value) {
    if (c === '(') depth++;
    if (c === ')') depth--;
    if (/\s/.test(c) && depth === 0) { if (cur) out.push(cur); cur = ''; } else cur += c;
  }
  if (cur) out.push(cur);
  return out;
}

function fourSides(value) {
  const w = words(value);
  const [t, r = t, b = t, l = r] = w;
  return [t, r, b, l];
}

/** Physical longhands for one declaration (left-to-right, horizontal text). */
function longhands(property, value) {
  const logical = {
    'padding-inline': ['padding-left', 'padding-right'], 'padding-block': ['padding-top', 'padding-bottom'],
    'padding-inline-start': ['padding-left'], 'padding-inline-end': ['padding-right'],
    'margin-inline': ['margin-left', 'margin-right'], 'margin-block': ['margin-top', 'margin-bottom'],
    'margin-inline-start': ['margin-left'], 'margin-inline-end': ['margin-right'],
    'margin-block-start': ['margin-top'], 'margin-block-end': ['margin-bottom'],
    'inset-inline': ['left', 'right'], 'inset-block': ['top', 'bottom'],
    'border-inline-width': ['border-left-width', 'border-right-width'],
    'border-block-width': ['border-top-width', 'border-bottom-width'],
    'border-inline-start-width': ['border-left-width'], 'border-inline-end-width': ['border-right-width'],
    'border-inline-color': ['border-left-color', 'border-right-color'],
    'border-block-color': ['border-top-color', 'border-bottom-color'],
    'border-inline-start-color': ['border-left-color'], 'border-inline-end-color': ['border-right-color'],
    'border-inline-style': ['border-left-style', 'border-right-style'],
    'border-inline-start-style': ['border-left-style'], 'border-inline-end-style': ['border-right-style'],
    'border-block-style': ['border-top-style', 'border-bottom-style'],
    'border-start-start-radius': ['border-top-left-radius'], 'border-start-end-radius': ['border-top-right-radius'],
    'border-end-end-radius': ['border-bottom-right-radius'], 'border-end-start-radius': ['border-bottom-left-radius'],
    'width': ['width'], 'height': ['height'],
  };
  if (logical[property]) return logical[property].map((p) => [p, value]);
  const sided = { padding: 'padding-%', margin: 'margin-%', inset: '%', 'border-width': 'border-%-width', 'border-color': 'border-%-color', 'border-style': 'border-%-style' };
  if (sided[property]) {
    const v = fourSides(value);
    return SIDES.map((s, i) => [sided[property].replace('%', s), v[i]]);
  }
  if (property === 'border-radius') {
    const v = fourSides(value);
    return CORNERS.map((c, i) => [`border-${c}-radius`, v[i]]);
  }
  if (property === 'gap') {
    const [row, col = row] = words(value);
    return [['row-gap', row], ['column-gap', col]];
  }
  if (property === 'flex') {
    // CSS's flex shorthand, by its own rules.
    const keywords = { auto: ['1', '1', 'auto'], none: ['0', '0', 'auto'], initial: ['0', '1', 'auto'] };
    const w = words(value);
    let parts = keywords[value];
    if (!parts && w.length === 1 && /^-?[\d.]+$/.test(w[0])) parts = [w[0], '1', '0%'];
    if (!parts && w.length === 2 && /^-?[\d.]+$/.test(w[1])) parts = [w[0], w[1], '0%'];
    if (!parts && w.length === 2) parts = [w[0], '1', w[1]];
    if (!parts && w.length === 3) parts = w;
    if (!parts) throw new Error(`flex: ${value}`);
    return [['flex-grow', parts[0]], ['flex-shrink', parts[1]], ['flex-basis', parts[2]]];
  }
  if (property.startsWith('border-') && /-(start|end)-/.test(property)) throw new Error(`unmapped ${property}`);
  return [[property, value]];
}

/** The resolved longhands a set of classes gives an element and its children. */
function resolve(set) {
  const classes = set.split(/\s+/);
  const ordered = ds.getClassOrder(classes).map(([c, order]) => {
    if (order === null) throw new Error(`Tailwind does not order "${c}"`);
    return [c, order];
  });
  ordered.sort((a, b) => (a[1] < b[1] ? -1 : a[1] > b[1] ? 1 : 0));
  const result = { self: {}, children: {} };
  for (const target of ['self', 'children']) {
    const custom = new Map(initials);
    const real = [];
    for (const [c] of ordered) {
      for (const [t, property, value] of declarations(cssOf(c))) {
        if (t !== target) continue;
        if (property.startsWith('--')) custom.set(property, value);
        else real.push([property, value]);
      }
    }
    for (const [property, value] of real) {
      let v = substitute(value, custom);
      if (v === null) { for (const [p] of longhands(property, '0')) delete result[target][p]; continue; }
      v = evaluateCalcs(remToPx(v)).replace(/\s+/g, ' ').trim();
      for (const [p, lv] of longhands(property, v)) result[target][p] = lv;
    }
    // Line clamping is three -webkit- properties in CSS; Typeset has one.
    const lc = result[target]['-webkit-line-clamp'];
    if (lc !== undefined) {
      delete result[target]['-webkit-line-clamp'];
      delete result[target]['-webkit-box-orient'];
      if (result[target].display === '-webkit-box') delete result[target].display;
      result[target]['line-clamp'] = lc;
    }
    // Safari's prefixed copy of box-decoration-break.
    delete result[target]['-webkit-box-decoration-break'];
  }
  return result;
}

// Values are resolved here so the Rust theme holds plain CSS values:
// `--theme(--x, initial)` references followed, `calc()` evaluated.
const allTheme = new Map(themeVariables());
function themeValue(value) {
  const ref = value.match(/^--theme\((--[\w-]+), initial\)$/);
  if (ref) return themeValue(allTheme.get(ref[1]));
  return value.includes('calc(') ? evaluateCalcs(value) : value;
}
const theme = [...allTheme]
  .filter(([name]) => THEME_NAMESPACES.some((re) => re.test(name)))
  .map(([name, value]) => [name, themeValue(value)]);

// ---- Run -----------------------------------------------------------------------

const listed = ds.getClassList().map(([name]) => name);
const supported = listed.filter((name) => SUPPORTED.some((re) => re.test(name)));
const singles = [...new Set([...supported, ...EXTRA])];

// Compile everything once first so every @property initial value is known.
for (const c of [...singles, ...SETS.flatMap((s) => s.split(' '))]) cssOf(c);

// A gradient piece alone paints nothing, so each is checked inside a whole
// gradient: a direction with stops, or stops with a direction.
const GRADIENT_STOP = /^(from|via|to)-/;
const GRADIENT_DIRECTION = /^bg-(linear-to-|radial)/;
const withContext = singles.map((c) => {
  if (GRADIENT_STOP.test(c) && /\d%$/.test(c)) return `bg-linear-to-r from-red-500 via-green-500 to-blue-500 ${c}`;
  if (GRADIENT_STOP.test(c)) return `bg-linear-to-r ${c}`;
  if (GRADIENT_DIRECTION.test(c)) return `${c} from-red-500 to-blue-500`;
  return c;
});
const entries = [];
for (const set of [...new Set([...withContext, ...SETS])]) {
  const classes = set.split(' ');
  const sort = Object.fromEntries(classes.map((c) => [c, sortKey(c)]));
  entries.push({ classes: set, ...resolve(set), sort });
}
for (const c of UNSUPPORTED) {
  if (supported.includes(c) || EXTRA.includes(c)) throw new Error(`${c} is both supported and not`);
  // Each is a real Tailwind class, so refusing it is a decision, not a gap.
  cssOf(c);
}

const fixture = {
  generator: 'scripts/tailwind/generate.mjs',
  tailwindcss: VERSION,
  note: 'Resolved CSS per class set: custom properties substituted, calc() evaluated, rem as px, logical properties physical (LTR), shorthands as longhands. Variant classes resolve as if their condition holds.',
  entries,
  unsupported: UNSUPPORTED,
};
const fixturePath = path.join(root, 'crates/otf-typeset-style/tests/fixtures/tailwind.json');
fs.mkdirSync(path.dirname(fixturePath), { recursive: true });
// One entry per line, so a Tailwind upgrade's diff shows what changed.
const { entries: fixtureEntries, unsupported: fixtureUnsupported, ...header } = fixture;
const lines = [
  '{',
  ...Object.entries(header).map(([k, v]) => ` ${JSON.stringify(k)}: ${JSON.stringify(v)},`),
  ' "entries": [',
  fixtureEntries.map((e) => '  ' + JSON.stringify(e)).join(',\n'),
  ' ],',
  ` "unsupported": ${JSON.stringify(fixtureUnsupported)}`,
  '}',
];
fs.writeFileSync(fixturePath, lines.join('\n') + '\n');

const rust = `// @generated by scripts/tailwind/generate.mjs from tailwindcss ${VERSION}. Do not edit.
//
// Run \`tsr tailwind\` to regenerate.

/// The Tailwind CSS release the default theme and the class order come from.
pub(crate) const TAILWIND_VERSION: &str = ${JSON.stringify(VERSION)};

/// Tailwind's \`@theme default\` variables in the namespaces Typeset reads.
pub(crate) const DEFAULT_THEME: &[(&str, &str)] = &[
${theme.map(([n, v]) => `    (${JSON.stringify(n)}, ${JSON.stringify(v)}),`).join('\n')}
];

/// Tailwind's property order: a utility sorts by the positions of its
/// properties in this list.
pub(crate) const PROPERTY_ORDER: &[&str] = &[
${PROPERTY_ORDER.map((p) => `    ${JSON.stringify(p)},`).join('\n')}
];

/// The bit each supported variant sets in a class's sort key.
pub(crate) const VARIANT_ORDER: &[(&str, u32)] = &[
${VARIANTS.map((v) => `    (${JSON.stringify(v)}, ${variantOrder.get(v)}),`).join('\n')}
];
`;
fs.writeFileSync(path.join(root, 'crates/otf-typeset-style/src/generated.rs'), rust);

console.log(`tailwindcss ${VERSION}: ${theme.length} theme variables, ${PROPERTY_ORDER.length} properties, ` +
  `${supported.length} listed, ${singles.length} classes in all, ${SETS.length} sets, ${UNSUPPORTED.length} unsupported`);
