# Typeset — Plan

*An [Open Tech Foundation](https://opentechf.org/) project · draft 2026-12-15*

> Lay out a tree of HTML-like tags, styled with CSS or Tailwind classes, into pages
> and images: PDF, SVG, PNG, JPEG, WebP, AVIF. Pure Rust, no `unsafe`, no
> JavaScript, no I/O. Bad input is an error that names the node, never a panic.

No time estimates. Work is ordered tasks; a task is done when its checks pass.

---

## 1. Goal and non-goals

**Goal:** the documents and images servers actually generate — invoices,
receipts, statements, reports, certificates, tickets, labels, social cards —
written as JSX with Tailwind classes, the way people and AI agents already
write UI.

**Non-goals:**
- **A browser.** No HTML parsing, no CSS text, no selectors or cascade, no
  floats, no scripting. Full-fidelity layout belongs to the browser project.
- **Running JS.** The caller evaluates its templates; Typeset receives plain
  data (§3).
- **Fetching.** Images and fonts arrive as bytes. Typeset never reads
  system fonts; with the default `bundled-fonts` feature, Noto Sans and its
  symbol subsets (from `otf-fonts-bundled`, OFL-1.1) are compiled in as a
  fallback after the caller's fonts, never ahead of them.

## 2. Decisions

| # | Decision |
|---|---|
| D1 | Input is a data tree of four node kinds; tag names only pick default styles. |
| D2 | Styling is CSS properties in a `style` object, over a base stylesheet the options pick: `Base::Browser` (the default, the HTML spec's) or `Base::Tailwind` (its preflight on top). Tailwind v4 utilities in `className` are an optional layer over that core, behind the `tailwind` feature (on by default). No CSS file. |
| D3 | A `theme` option extends or overrides the default theme (colours, fonts, spacing, breakpoints), like Tailwind's `@theme`. |
| D4 | Anything unsupported fails loudly: `ERR_TREEFRAME_UNSUPPORTED: class "float-left" at Invoice > div[2]`. Never silently dropped. Known gaps carry a hint, a supported alternative where there is one; `validate` lists every problem before layout at once, and `docs/SUPPORTED.md` is generated from the same tables. |
| D5 | Layout: block, inline, flex, simple grid, tables, absolute/fixed. Fragmentation is designed in from the start, not added later. |
| D6 | `fixed` boxes repeat on every page and are placed on the whole sheet, margins included, so headers and footers sit in the margins. This departs from CSS, where they are placed inside the page area; it is documented. |
| D7 | Page numbers are placeholders (`<PageNumber/>`, `<PageCount/>`) filled in after pagination. No callbacks into the caller. |
| D8 | Typeset paints straight into a 2D-Engine `Scene` (`otf-treeframe-paint`); `otf-2d-engine-draw` stays the absolute-position API for images. Shared helpers (colour and SVG path parsing) come from `draw`. |
| D9 | One scene per page, three kinds of output: PDF via `otf-pdf-write`, SVG via `otf-2d-engine-svg`, raster via `otf-2d-engine-cpu` plus the otf-pixels encoders. SVG text is written as glyph outlines, so it renders the same everywhere without embedded fonts. |
| D10 | The JSX runtime, TypeScript types and the `runtime:` module live in ES-Runtime, not here. |

## 3. Input model

```jsonc
{ "type": "div", "className": "flex gap-4 p-6", "style": { "width": 320 },
  "id": "totals", "children": [
    { "type": "#text", "text": "Total" },
    { "type": "img", "src": "logo", "className": "h-8" },
    { "type": "PageNumber" } ] }
```

- **Node kinds:** container (any tag), text, image (`img`), vector
  (`svg` with `path`, `rect`, `circle`, `ellipse`, `line`, `polyline`,
  `polygon` and `g`, styled by `fill`, `stroke`, `stroke-width`, `viewBox`). This covers inline
  icon sets such as Lucide, which agents use constantly.
- **Tags:** default styles for `div p span h1–h6 ul ol li table thead tbody
  tfoot tr th td caption a img strong em b i u s small sub sup br hr code pre section
  article header footer nav main aside figure figcaption blockquote address
  mark`, from the base styles (§4). Any other tag is an error.
- **`src`:** a key into `resources.images`, or the bytes themselves.
- **`a href`:** `https://…`, `mailto:…` and `tel:…` become links, checked
  for shape (a `mailto:` holds addresses and `?name=value` headers, RFC 6068;
  a `tel:` a global `+` number or a local one with `phone-context`, RFC 3966);
  `#id` jumps to the node with that `id`. Other schemes are unsupported.
- **`alt`:** on `img` and `svg` (HTML's `svg` has none): what it shows, in
  words; `""` says it is decoration. **`scope`:** on `th`, as in HTML. Both
  are for a PDF's structure (§6).
- **`dir`:** `"ltr", `"rtl"` or `"auto"`, inherited, `ltr` when no node
  sets it. It sets the base direction of the paragraphs inside (and CSS
  `direction`: `text-start`, logical classes such as `ps-*` and `space-x-*`,
  flex rows and block placement follow it), and decides whether `rtl:` and
  `ltr:` classes apply. `auto` takes the direction of the first strong
  character of the text inside, skipping nodes with their own `dir`, as
  HTML does; it suits user-supplied text such as names. On an inline
  element it isolates the text, as HTML does: what is inside does not
  reorder what is around it.
- **`lang`:** a BCP 47 tag (`en`, `he-IL`, `sr-Latn`), checked for shape,
  inherited. It is its text's language for otf-fonts (language forms, line
  breaks), each span having its own, and for `text-transform`, which reads a word across elements (Chrome does not).
  The root's is the document language: the PDF `/Lang` in T5.
- **Rust API:** build the tree directly, or deserialize it from JSON (our own
  small reader, with limits).

## 4. Styling

**Base styles** (`base`, an option of every output):
- **`Base::Browser`**, the default: the HTML spec's UA stylesheet (§15.3).
  Headings are large and bold, paragraphs, lists and quotations have
  margins, `ul` nests disc, circle and square, `ol` counts, links with an
  `href` are blue and underlined, and boxes are `content-box`. The page has
  no margin of its own (margins are a page option). One rule is not the
  spec's but Chrome's and Firefox's: a `font-family` of exactly `monospace`
  starts from 13 px, and sizes that only follow their parent's (`em`, `%`,
  none) scale by 13/16 with it.
- **`Base::Tailwind`**: Tailwind's preflight over it, which its classes are
  written for: no margins or list markers, `border-box`, 0 px solid borders.
- In both, a page never breaks right after a heading, and `th` takes an
  alignment set above it, as browsers have it.

**The CSS core** is every property in `docs/SUPPORTED.md`, in `style`
objects. It is complete without Tailwind: with the `tailwind` feature off,
a non-empty `className` is `ERR_TREEFRAME_UNSUPPORTED` with a hint. CI builds
and tests that (`tsr test:css`).

**List markers** hang outside the item (`list-style-position: inside` is
unsupported): bullets are shapes at the size and place Chrome draws them,
numbers (decimal, alpha, roman) are text ending a space before the item.

**Tailwind v4 subset:**
- **Layout:** `block flex grid inline inline-block hidden`, `relative absolute
  fixed`, `inset-*`, `overflow-hidden`.
- **Box:** `w-* h-* min-* max-* size-*`, `p-* m-*` (negatives too), `gap-*`,
  `space-x/y-*`, `border*`, `rounded*`, `divide-*`.
- **Flex and grid:** `flex-row/col/wrap`, `grow`, `shrink`, `basis-*`,
  `justify-* items-* self-* content-*`, `grid-cols-*`, `col-span-*`,
  `grid-rows-*`.
- **Text:** `font-*` (family, weight), `italic`, `text-*` (size, colour, align),
  `leading-* tracking-*`, `underline line-through`,
  `uppercase lowercase capitalize`, `truncate line-clamp-*`, `whitespace-*`,
  `break-words`.
- **SVG:** `fill-*`, `stroke-*` (colour and width); an `svg`'s
  presentation attributes sit under every class, as in browsers.
- **Paint:** `bg-*`, gradients (`bg-linear-to-*`, `bg-radial` with
  `/srgb`, `/oklab` and arbitrary shape, size and `at` position,
  `from/via/to-*`; `bg-conic` in images and SVG, not in PDF), the table `display` values
  (`table`, `table-row`, `table-cell`, `table-caption` and the row groups;
  not `table-column` or `inline-table`), `caption-top` and `caption-bottom`,
  `opacity-*`, `shadow-*`, `inset-shadow-*`, `ring-*` (`ring-offset-*`,
  `ring-inset`), `inset-ring-*`, `rotate-* scale-* translate-*`,
  `mix-blend-*`, `bg-blend-*`, `isolate`, `drop-shadow-*`, `text-shadow-*`,
  `mask-*` (linear and radial gradients, images by key, and the longhands;
  not `mask-conic-*`, `mask-subtract`, `mask-exclude`, `round` or `space`),
  `box-decoration-clone`, `object-contain/cover`.
- **Print:** `break-before-* break-after-* break-inside-*`.

**Value syntax and variants:**
- Arbitrary values (`w-[120px]`, `text-[#0f766e]`) and the `/` opacity
  modifier (`text-green-600/20`) are supported.
- Breakpoint variants (`md:`, `lg:`) are checked against the page or image
  width, and `print:` always applies.
- `dark:` applies when the `color_scheme` option is `Dark` (default
  `Light`), the core's `prefers-color-scheme`. The scheme sets no colour
  itself, and the image background stays what its option says.
- `hover:`, `focus:` and the other state variants are errors (D4).
- Units: CSS px (1/96 in) and `rem` = 16 px; the default spacing step is
  0.25 rem.

**Checked against Tailwind:** TreeFrame checks each class against the CSS that
Tailwind v4 generates for it. `tsr reference:tailwind` checks here that every
class the reference lists is one Tailwind has.

**Hints, validation and the reference:**
- Every known gap is in a table with a hint: tags and attributes in
  `otf-treeframe-nodes`, classes, variants, `style` properties and what only
  layout refuses in `otf-treeframe-style`. Errors carry the hint, render
  errors included.
- `validate` runs every check the tree, its computed styles, the images
  and the fonts decide, in the order rendering makes them, but collects
  every problem instead of stopping: options, styles, images, then what
  layout checks before measuring (table structure and collapsed borders,
  `vertical-align` on inline boxes,
  masks on inline elements, SVG paint and paths, text with no font); for
  PDF/UA, the structure (§6). The first
  diagnostic is always the error a render returns. A test replays the
  fuzz corpus to keep them in step, and the render fuzz target asserts it.
- Only what needs the layout itself is left to rendering:
  - more pages than `max_pages`;
  - an `#id` link whose target lands on no page (a `hidden` element, say);
  - more layers inside each other than 2D-Engine takes (256);
  - under a PDF/A profile, what is drawn: transparency (PDF/A-1) and
    characters no font has.

  When `validate` finds nothing, rendering fails only for these (or when
  an output writer does).
- `docs/SUPPORTED.md`, `docs/supported.json` and `docs/tree.schema.json`
  are generated from the engine's tables, the class list by probing the
  class parser itself; `tsr ci` fails when they are stale, and `tsr
  reference:tailwind` fails if they list a class Tailwind does not
  generate.

**Compositing** (CSS Compositing 1, Masking 1, Filter Effects 1):
- A stacking context is an isolated group. It gets a layer when something in
  it blends, so a blend stops at `isolate`, a `z-index`, opacity, a
  transform, a filter or a mask, and passes through plain clips.
- Opacity, blending, isolation and `drop-shadow()` on an inline element
  apply to all it holds as one, over every line. A mask there is an error,
  as is an absolute box inside such an element.
- `drop-shadow()` takes the blur's standard deviation, `text-shadow` a blur
  radius, twice that. Text casts its shadow as if opaque, whatever its own
  colour's alpha.
- One `background-blend-mode`, `mask-size`, `mask-position` and so on
  applies to every layer; lists of them are not read.
- Known difference: a gradient background is not repeated under a
  translucent border, where browsers start it again; it runs on instead.

## 5. Layout and pagination

**Layout:**
- **Block and inline:** margins, padding and borders. Text lines come from
  Fonts' rich-text layout (§8). Inline images and inline-blocks sit on the
  line as atoms.
- **Flex:** the full single-line and wrapping algorithm, including `grow`,
  `shrink`, `basis` and `gap`.
- **Grid (simple):** fixed, `fr` and `auto` tracks; `gap`; column and row
  spans; items placed in order; `justify-content` and `align-content`
  place the tracks. No named areas and no subgrid.
- **Table:** fixed and automatic column widths, `colspan` and
  `rowspan` (0 is to the end of the row group), and captions above or below
  the grid, as wide as the table and outside its border and background.
  Both border models: collapsing (preflight's default; borders on the
  table, row groups, rows and cells merge per CSS 2 §17.6.2.1) and separate
  with `border-spacing`. `thead` first and `tfoot` last; cells stretch to
  their row and align their content by `vertical-align` (middle by default).
  Height that a spanning cell or the table's own `height` adds is shared as
  Chrome shares it (measured: `row_heights_are_shared_as_in_chrome`). The
  backgrounds of rows and row groups show behind their cells only, a
  spanning cell showing those of the row it starts in. Rows a cell spans
  stay on one page when they fit; past that the cell goes on with its rows.
  A caption stays with its table's first or last rows. A grid may have a
  million cells, columns times rows; columns that only a `colspan` makes
  are dropped, as in browsers.
  A `tr` directly in a `table` gets an implied `tbody`, as HTML's parser
  gives it. Not yet, each an `ERR_TREEFRAME_UNSUPPORTED`: `col` and
  `colgroup` (and Tailwind's `table-column*`); table parts outside a table; other misplaced table content (text, a
  block, or a cell where a row or group belongs); dashed and dotted
  collapsed borders. Collapsed outer borders lie wholly inside the table's
  box. This is deliberate: CSS 2.1 §17.6.2 puts half of each outside, but
  Chrome and Firefox both draw them inside (a table with 1 px collapsed
  borders around two 20 px cells measures 43 px, its left line at its
  edge, checked in both). Templates are written and checked in browsers, so
  matching them wins over the letter of CSS 2.1. Cells meet in the middle of
  the lines between them, and lines are drawn on whole pixels, as in Chrome.
  Column widths are Chromium's algorithm (`table_layout_utils.cc`, CSS Tables
  3 §3.9.3), also for `colspan`, percentages and columns with a width.
  `scripts/chrome/tables.mjs` measures tables in Chrome for `tests/tables.rs`;
  with `--random` it measures random ones for a sweep. One Chrome quirk is
  left out: a collapsing table with no border at all on the right of a row
  takes the next row's left one for it.

**Pagination:**
- **Lines:** a block breaks between lines. Orphans and widows default to 2.
  Headings keep with the next block (`break-after: avoid`).
- **Tables:** rows break between rows, `thead` and `tfoot` repeat on each
  page, and a row stays whole unless it is taller than a page.
- **Flex:** columns break between items; a flex row moves to the next page
  whole.
- **Explicit breaks** come from the `break-*` classes. A break to a side
  (`break-*-left`, `-right`, and `recto` or `verso` in `style` objects,
  which Tailwind has no class for) adds a blank page when the next page
  would be on the other side. Recto is the right page left to right and the
  left page under `dir="rtl"` (the root's direction). The first page is
  recto, unless the first box asks for a side, which then makes the first
  page that side with no blank page before it (CSS Paged Media 3 §3.3,
  "Page Progression": the UA must suppress the empty first pages);
  pages alternate from there. A blank page holds the `fixed` boxes and
  nothing else, and counts for `<PageNumber/>`, `<PageCount/>` and
  `max_pages`.
- **Pages:** page size and margins are render options. Sizes are the CSS
  Paged Media 3 §7.1 keywords (A5, A4, A3, B5, B4, JIS-B5, JIS-B4, letter,
  legal, ledger, upright as the spec gives them) or a width and height in
  px, pt, mm or inches; `landscape()` and `portrait()` turn them, as
  `size: A4 landscape` does, and turning twice is turning once. A side
  that is zero, negative or not finite is `ERR_TREEFRAME_INVALID`. `fixed` boxes repeat on
  every page (D6), and page placeholders are filled in after all pages are
  known (D7).
- **How:** the flow is laid out once at the page area's width, then cut into
  pages at break points: between lines, and between in-flow siblings
  (blocks, flex column items, grid rows, table rows). A table row, a
  `thead` or `tfoot`, an inline block, a flex row, an image or a transformed
  box moves whole; a box taller than a page breaks inside it as a last
  resort, and cuts through it if nothing else fits. A box cut by a break has
  no border, radius or padding at the cut, and runs to the foot of the page
  area, as Chrome draws it (`box-decoration-break: slice`, the default and
  `box-decoration-slice`). With `box-decoration-clone` each piece has its
  own, on every page and, for an inline box, on every line, and the content
  makes room for them. A margin at a break is dropped.
- **Placeholders:** `<PageNumber/>` and `<PageCount/>` are laid out with a
  guess, the flow is paginated, and the pass repeats with the real numbers
  until they stop changing (at most three passes). In a `fixed` box they
  take each page's own number.
- **Limits:** `max_pages`, 1,000 by default, is `ERR_TYPESET_LIMIT` when the
  flow needs more pages.

## 6. Output

| Function | Output |
|---|---|
| `render_pdf(tree, options)` | Pages via `PdfWriter::add_scene`. Also: links (`https:`, `mailto:`, `tel:`), `#id` jumps, bookmarks from `h1`–`h6`, metadata (title, author, subject, keywords, `lang`) |
| `render_svg(tree, options)` | One page as an SVG string: paths, gradients, clips, opacity and blend groups; images as data URIs; text as glyph outlines |
| `render_image(tree, options)` | One page at `width × height`; PNG, JPEG, WebP or AVIF through otf-pixels; a device-pixel ratio option |
| `render_scenes(tree, options)` | The page scenes, for callers that draw or write them themselves |

**Structure.** Every PDF is tagged. `structure.rs` makes the elements from
TreeFrame's accessibility tree (`AccessTree`), before layout: headings, paragraphs (one around
each run of text that has none), lists with labels and bodies, tables with
header scopes and spans, figures with their `alt`, links, and `Span`s for
another language. The first page's scene opens them all, empty, in the order
of the tree, and painting names the element of each run of text and each
image, so reading order does not follow painting order. Everything else is
an artifact: backgrounds, borders, shadows, text decorations, and what
repeats on later pages.

**Profiles.** `PdfOptions::profile`: PDF/UA-1 and one of PDF/A-1a, 1b, 2a,
2b, 2u, 3a, 3b, 3u. otf-pdf's writer holds the rules; `validate` has it check
the structure alone, with nothing drawn, so the rules are in one place. A
violation is an error at its node; the writer names boxes only as artifacts,
so for transparency Typeset looks for the node whose style brings it.
`tsr verapdf` has veraPDF check the invoice, report and statement (PDF/UA-1,
PDF/A-2b) and a small document in every profile.

JPEG images pass into the PDF without being decoded and re-encoded where the
writer allows it.

## 7. Security and limits

- No I/O, no `unsafe`, no panics on any input. The JSON reader, the class
  parser and layout are fuzzed.
- **Limits, each with a default and an error naming the limit:** nodes, tree
  depth, text bytes, pages, page and image size, decoded image pixels.
- **Cancelling:** `PageOptions::cancel` takes a `CancelToken`, checked
  between nodes while computing styles, laying out and painting, between
  images, and between pages; the render returns `ERR_TREEFRAME_CANCELLED`.
  Rasterizing and encoding one image, and writing a PDF's fonts, each run
  to their end.
- **Text stays text.** Nothing is parsed as markup, so data cannot inject
  anything.

## 8. Crates and dependencies

```
otf-treeframe-nodes   node types, node paths, limits, JSON reader, errors
otf-treeframe-style   base styles, CSS properties, Tailwind classes, theme
otf-treeframe-layout  box tree, block/inline/flex/grid/table, fragmentation
otf-treeframe-paint   a laid-out page into a Scene, hit testing, accessibility tree
otf-typeset           pages, page numbers, the page limit; features: pdf, svg, raster
```

The first four are [TreeFrame](https://github.com/Open-Tech-Foundation/TreeFrame)'s,
from crates.io. They began here, as `otf-typeset-{tree,style,layout,paint}`, and
moved so that a program with no pages, such as the OTF Web Browser drawing its
interface, need not depend on a document engine. A fix to the tree, styles,
layout or painting is made there. `otf-typeset` has what is about documents:

- `tree.rs`: `Tree`, with the fields `PageNumber` and `PageCount`;
- `pages.rs`: which side a page is on, blank pages, margins, `fixed` boxes on each
  sheet, page numbers, `max_pages`;
- `structure.rs`: PDF's elements from the accessibility tree;
- `error.rs`: TreeFrame's errors pass through with their `ERR_TREEFRAME_*` codes;
  only the page limit has its own, `ERR_TYPESET_LIMIT`.

**Allowed dependencies:** `otf-treeframe-{nodes,style,layout,paint}` 0.1, `otf-fonts` 0.12+, `otf-2d-engine-{geom,color,scene,draw}`,
`otf-2d-engine-cpu` and `otf-pixels` (feature `raster`), `otf-2d-engine-svg`
(feature `svg`), and `otf-pdf` 0.9+ with `write` (feature `pdf`). Nothing else at run time. `otf-pdf` reads compressed streams with `otf-compress`, whose Brotli
decoder brings `alloc-no-stdlib` (BSD-3-Clause): `deny.toml` allows that
licence for that one crate, as Fonts does. The default `bundled-fonts` feature adds
`otf-fonts-bundled`, whose Noto fonts are OFL-1.1 font data: `deny.toml`
allows that licence for that crate only, as Fonts does.

**Where the 2D-Engine crates come from:**
- `geom`, `color`, `scene`, `draw`, `cpu` and `svg` are on crates.io at 0.9.0; use
  those, never local path dependencies.
- `otf-2d-engine-testing` stays `publish = false` on purpose. The golden
  images take it as a git dev-dependency pinned to a commit, allowed for that
  one crate in `deny.toml`. Dev-dependencies are dropped on publish, so CI
  works and the published crates are unaffected.

**Needed from the other repos:**

| Repo | Need | Needed by |
|---|---|---|
| Fonts | **Rich-text layout:** styled runs (font, size, weight, colour, decoration, link range) and inline atoms with a width and a baseline, in one paragraph. *Done:* `layout_spans` in otf-fonts 0.6, which T3 uses | T3 |
| 2D-Engine | A release of `raster` and `cpu` on otf-fonts 0.6. *Done:* 2D-Engine 0.3.0 reads fonts through `otf-fonts-core`, one copy with Typeset's, and records each font's face (`SceneBuilder::add_font`) | T5 |
| 2D-Engine | The CPU renderer filled an even-odd path solid across whole 256 px tiles inside it. *Done:* fixed in 0.3.0. Border rings stay one non-zero path, because the same path clips multi-coloured borders and clips are non-zero (D-73) | T4 |
| 2D-Engine | Blend modes beyond source-over (`mix-blend-*`). *Done:* 2D-Engine 0.6 has the 16 CSS shares with PDF, soft masks and drop shadows; `plus-lighter` and `plus-darker` stay errors | T6 |
| Fonts | Still open after otf-fonts 0.9, each an `ERR_TREEFRAME_UNSUPPORTED` until then: **(2)** alignment to the line box, for `align-top` and `align-bottom`; **(5)** a `break-spaces` mode where preserved spaces take room and wrap instead of hanging (`whitespace-break-spaces` lays out as `pre-wrap` meanwhile); Also, from Typeset's side: an absolutely positioned box with neither `left` nor `right` takes its static position from the left even in `rtl`; `align-text-top` and `align-text-bottom` on inline text (they work on images and inline blocks), and `word-break` is the paragraph's, as `layout_spans` takes one per layout | T5 |
| Fonts | A right-to-left line too wide for its box should start at the box's right edge and run out to the left, as in Chrome (CSS Text 3 aligns such lines to the start). It starts at the left edge: `layout.rs` takes negative free space as 0 | — |
| Fonts | **Waiting, next round:** a bundled monospaced face, Noto Sans Mono, in `otf-fonts-bundled`, next to Noto Sans | `font-mono` |
| TreeFrame | **Waiting, next round, after Fonts:** using that face for `monospace`, and for nothing else. Until then `font-mono` and `code` are set in Noto Sans when no font is added. Typeset cannot add the face itself: with no font of the caller's, other text would be set in it too | `font-mono` |
| 2D-Engine | **`otf-2d-engine-svg`:** a scene-to-SVG writer, the vector counterpart of `otf-pdf-write`. *Done:* on crates.io at 0.3.0 | T3b |
| 2D-Engine | Blurred shadows for `shadow-*`. *Done:* 2D-Engine 0.4.0 draws them (D-99), and otf-pdf 0.5.0 writes them | T3 |
| 2D-Engine | `otf-2d-engine-svg` 0.6 places a pattern's content in the space around it, but SVG measures it from the tile's `x` and `y`: a tile whose rectangle does not start at the origin draws wrong or not at all. Typeset draws its tiles at the origin and moves the paint | — |
| PDF | Write blend modes (`/BM`) and transparency-group flags (`/I`, `/K`); jumps to positions inside a page. *Done:* otf-pdf 0.6 | T5 |
| PDF | A release on 2D-Engine 0.3 and otf-fonts 0.7. *Done:* otf-pdf 0.4.0, and 0.5.0 on 2D-Engine 0.4, one copy of each with Typeset's | T5 |

## 9. Tasks

- **T0 — Repository.** Workspace, CI (fmt, clippy, test, deny, fuzz build),
  `AGENTS.md`, changelog, release tooling as in the other repos, and a golden
  image harness (reuse `otf-2d-engine-testing`, §8; it arrives with the first
  goldens in T3).
- **T1 — Tree.** `otf-treeframe-nodes`, as it is now (§8): node types, validation with node paths,
  limits, JSON reader.
  *Check:* fuzz target runs clean; every limit has a test.
- **T2 — Style.** Class parser, Tailwind table, theme, `style` object, variants,
  D4 errors. *Check:* every supported class matches the Tailwind v4 fixture.
  *Done:* 7,925 classes and 34 class sets match Tailwind 4.3.5's CSS and sort
  order; 51 real Tailwind classes Typeset lacks fail as unsupported.
  The fixture is now TreeFrame's.
- **T3 — Single page and images.** Block, inline, flex and positioned layout;
  painting; `render_image`. *Check:* social card, badge and certificate goldens.
  *Done:* the three goldens render byte for byte; layout tests check boxes
  against what browsers lay out; a `render` fuzz target runs hostile JSON
  through styles, layout and painting. Layout recurses once per nesting
  level, about 2.5–4.5 KB of stack each in a release build; the default
  depth limit is 128, which fits a 2 MiB thread stack (4 MiB in debug); results are memoised, so nested flex containers
  cost polynomial, not exponential, time.
- **T3b — SVG.** `render_svg` on `otf-2d-engine-svg`. *Check:* the T3 goldens,
  rasterized back, match their PNG output within tolerance; the output
  validates against SVG 1.1.
  **First release** after T3b (covers what Satori and Takumi are used for).
- **T4 — Tables, grid, inline SVG.** *Check:* invoice and report goldens on one
  page; a Lucide icon set renders.
- **T5 — Pages and PDF.** Fragmentation, repeating `fixed` boxes and `thead`,
  page placeholders, links, bookmarks, metadata, `render_pdf`. *Check:* 40-page
  statement golden. Every page's text extracts back through otf-pdf in order.
  *Done:* `render_pdf` writes the statement as 40 letter pages; four
  goldens (an overview of every page, and pages 1, 2 and 40) render byte
  for byte; each page's text reads back through otf-pdf in order, with the
  repeated header, table head and foot, and "Page k of 40". The invoice and
  report render as one-page PDFs whose pixels match their image output.
  Links, `#id` jumps, h1–h6 bookmarks, title, author and `lang` are checked
  by reading the PDF back.
- **T6 — Hardening.** Fuzzing the whole pipeline, limits under hostile trees,
  committed benches against react-pdf, Satori and Takumi on the same templates.
  *Done:* the fuzz targets edit inputs as trees (`fuzz/src/lib.rs`), and
  `tsr fuzz` fails when under 20% of a target's inputs are rendered; a
  `CancelToken` stops a render between nodes and pages (§7); `bench/` times
  the same templates in each library, and writes the README's table.
- **T7 — Agent corpus.** A committed set of templates written by AI agents
  (invoice, receipt, report, card). *Check:* no unsupported-class errors beyond
  those listed in the docs; every gap found is fixed or documented.

**Later:**
- An attached invoice XML (Factur-X/ZUGFeRD) in PDF/A-3.
- Vertical writing.

## 10. ES-Runtime integration (its own D-number there)

- A JSX runtime (`jsxImportSource`) that builds the plain tree. No React.
- TypeScript types, including the Tailwind class strings where practical.
- A `runtime:` module exposing `renderPdf` and `renderImage`. Work runs off the
  isolate thread, uses the runtime's cancellation, and needs no capability:
  bytes in, bytes out.
- `deny.toml` gets an OFL-1.1 exception for the bundled Noto fallback
  (accepted 2026-12-15).
- Docs: one API reference page, one guide, one internals page.

## 11. Open questions

1. The module name in ES-Runtime: a new `runtime:typeset`, or functions
   added to `runtime:pdf` and `runtime:images`?
2. `<PageNumber/>` and `<PageCount/>`, or a page-counter class of our own?
