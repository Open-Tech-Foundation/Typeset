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
| D4 | Anything unsupported fails loudly: `ERR_TYPESET_UNSUPPORTED: class "float-left" at Invoice > div[2]`. Never silently dropped. Known gaps carry a hint, a supported alternative where there is one; `validate` lists every problem before layout at once, and `docs/SUPPORTED.md` is generated from the same tables. |
| D5 | Layout: block, inline, flex, simple grid, tables, absolute/fixed. Fragmentation is designed in from the start, not added later. |
| D6 | `fixed` boxes repeat on every page and are placed on the whole sheet, margins included, so headers and footers sit in the margins. This departs from CSS, where they are placed inside the page area; it is documented. |
| D7 | Page numbers are placeholders (`<PageNumber/>`, `<PageCount/>`) filled in after pagination. No callbacks into the caller. |
| D8 | Typeset paints straight into a 2D-Engine `Scene`; `otf-2d-engine-draw` stays the absolute-position API for images. Shared helpers (colour and SVG path parsing) come from `draw`. |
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
  tfoot tr th td a img strong em b i u s small sub sup br hr code pre section
  article header footer nav main aside figure figcaption blockquote address
  mark`, from the base styles (§4). Any other tag is an error.
- **`src`:** a key into `resources.images`, or the bytes themselves.
- **`a href`:** `https://…`, `mailto:…` and `tel:…` become links, checked
  for shape (a `mailto:` holds addresses and `?name=value` headers, RFC 6068;
  a `tel:` a global `+` number or a local one with `phone-context`, RFC 3966);
  `#id` jumps to the node with that `id`. Other schemes are unsupported.
- **`dir`:** `"ltr"`, `"rtl"` or `"auto"`, inherited, `ltr` when no node
  sets it. It sets the base direction of the paragraphs inside (and CSS
  `direction`: `text-start`, logical classes such as `ps-*` and `space-x-*`,
  flex rows and block placement follow it), and decides whether `rtl:` and
  `ltr:` classes apply. `auto` takes the direction of the first strong
  character of the text inside, skipping nodes with their own `dir`, as
  HTML does; it suits user-supplied text such as names. On an inline
  element a direction different from its paragraph's is unsupported (D4):
  HTML would isolate it, and otf-fonts has no bidi isolation.
- **`lang`:** a BCP 47 tag (`en`, `he-IL`, `sr-Latn`), checked for shape,
  inherited. On a block it is its paragraphs' language for otf-fonts
  (language forms) and for `text-transform` (Turkish and Azerbaijani `i`).
  The root's is the document language: the PDF `/Lang` in T5. On an inline
  element a language different from its paragraph's is unsupported (D4)
  until otf-fonts takes a language per span (§8, item 7).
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
a non-empty `className` is `ERR_TYPESET_UNSUPPORTED` with a hint. CI builds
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
  `from/via/to-*`; `bg-conic` is unsupported), the table `display` values
  (`table`, `table-row`, `table-cell` and the row groups; not
  `table-caption`, `table-column` or `inline-table`),
  `opacity-*`, `shadow-*`, `rotate-* scale-* translate-*`,
  `mix-blend-*`, `object-contain/cover`.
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

**Checked against Tailwind:** a committed fixture maps each supported class to
the CSS that Tailwind v4 generates for it. The fixture is produced by a dev-only
script; neither Tailwind nor Node is needed at build or run time.

**Hints, validation and the reference:**
- Every known gap is in a table with a hint: tags and attributes in
  `otf-typeset-tree`, classes, variants, `style` properties and what only
  layout refuses in `otf-typeset-style`. Errors carry the hint, render
  errors included.
- `validate` runs every check the tree, its computed styles, the images
  and the fonts decide, in the order rendering makes them, but collects
  every problem instead of stopping: options, styles, images, then what
  layout checks before measuring (table structure and collapsed borders,
  an inline element's `lang` and `dir`, `vertical-align` on inline boxes,
  `mix-blend-*`, SVG paint and paths, text with no font). The first
  diagnostic is always the error a render returns. A test replays the
  fuzz corpus to keep them in step, and the render fuzz target asserts it.
- Only what needs the layout itself is left to rendering:
  - more pages than `max_pages`;
  - an `#id` link whose target lands on no page (a `hidden` element, say).

  When `validate` finds nothing, rendering fails only for these (or when
  an output writer does).
- `docs/SUPPORTED.md`, `docs/supported.json` and `docs/tree.schema.json`
  are generated from the engine's tables, the class list by probing the
  class parser itself; `tsr ci` fails when they are stale, and `tsr
  reference:tailwind` fails if they list a class Tailwind does not
  generate.

## 5. Layout and pagination

**Layout:**
- **Block and inline:** margins, padding and borders. Text lines come from
  Fonts' rich-text layout (§8). Inline images and inline-blocks sit on the
  line as atoms.
- **Flex:** the full single-line and wrapping algorithm, including `grow`,
  `shrink`, `basis` and `gap`.
- **Grid (simple):** fixed, `fr` and `auto` tracks; `gap`; column and row
  spans; items placed in order. No named areas and no subgrid.
- **Table:** fixed and automatic column widths, and `colspan`. `rowspan` comes
  later. Both border models: collapsing (preflight's default; borders on the
  table, row groups, rows and cells merge per CSS 2 §17.6.2.1) and separate
  with `border-spacing`. `thead` first and `tfoot` last; cells stretch to
  their row and align their content by `vertical-align` (middle by default).
  A `tr` directly in a `table` gets an implied `tbody`, as HTML's parser
  gives it. Not yet, each an `ERR_TYPESET_UNSUPPORTED`: `rowSpan`,
  `caption`, `col` and `colgroup` (and Tailwind's `table-caption`,
  `table-column*` and `caption-*`); other misplaced table content (text, a
  block, or a cell where a row or group belongs); dashed and dotted
  collapsed borders. Collapsed outer borders lie wholly inside the table's
  box. This is deliberate: CSS 2.1 §17.6.2 puts half of each outside, but
  Chrome and Firefox both draw them inside (a table with 1 px collapsed
  borders around two 20 px cells measures 43 px, its left line at its
  edge, checked in both). Templates are written and checked in browsers, so
  matching them wins over the letter of CSS 2.1.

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
  that is zero, negative or not finite is `ERR_TYPESET_INVALID`. `fixed` boxes repeat on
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
  `box-decoration-slice`). `box-decoration-clone` is
  `ERR_TYPESET_UNSUPPORTED`: its main use, an inline box repeating its
  padding and border on each line, needs otf-fonts to space every line end
  (§8), and for page breaks pagination would have to keep room for the
  repeated edges. A margin at a break is dropped.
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

JPEG images pass into the PDF without being decoded and re-encoded where the
writer allows it.

## 7. Security and limits

- No I/O, no `unsafe`, no panics on any input. The JSON reader, the class
  parser and layout are fuzzed.
- **Limits, each with a default and an error naming the limit:** nodes, tree
  depth, text bytes, pages, page and image size, decoded image pixels.
- A cancel/budget hook is checked during layout and painting, not only
  between pages.
- **Text stays text.** Nothing is parsed as markup, so data cannot inject
  anything.

## 8. Crates and dependencies

```
otf-typeset-tree    node types, node paths, limits, JSON reader, the shared
                    error and path types
otf-typeset-style   base styles, CSS properties, theme, computed styles; feature: tailwind (classes)
otf-typeset-layout  box tree, block/inline/flex/grid/table, fragmentation
otf-typeset         painting into Scene; features: pdf, svg, raster
```

Style and layout depend on `otf-typeset-tree`. The tree is the input contract
that ES-Runtime and Rust callers build: it changes rarely and carries its own
semver. The Tailwind table changes with every Tailwind release; keeping the
two apart means a Tailwind update never touches the contract crate.

**Allowed dependencies:** `otf-fonts` 0.7+, `otf-2d-engine-{geom,color,scene,draw}`,
`otf-2d-engine-cpu` and `otf-pixels` (feature `raster`), `otf-2d-engine-svg`
(feature `svg`), `otf-pdf` 0.4+ with `write` (feature `pdf`). Nothing else at
run time. `otf-pdf` reads compressed streams with `otf-compress`, whose Brotli
decoder brings `alloc-no-stdlib` (BSD-3-Clause): `deny.toml` allows that
licence for that one crate, as Fonts does. The default `bundled-fonts` feature adds
`otf-fonts-bundled`, whose Noto fonts are OFL-1.1 font data: `deny.toml`
allows that licence for that crate only, as Fonts does.

**Where the 2D-Engine crates come from:**
- `geom`, `color`, `scene`, `draw`, `cpu` and `svg` are on crates.io at 0.3.0; use
  those, never local path dependencies. `otf-typeset-style` parses colours
  with `draw`'s `parse_color` (D8).
- `otf-2d-engine-testing` stays `publish = false` on purpose. The golden
  images take it as a git dev-dependency pinned to a commit, allowed for that
  one crate in `deny.toml`. Dev-dependencies are dropped on publish, so CI
  works and the published crates are unaffected.

**Needed from the other repos:**

| Repo | Need | Needed by |
|---|---|---|
| Fonts | **Rich-text layout:** styled runs (font, size, weight, colour, decoration, link range) and inline atoms with a width and a baseline, in one paragraph. *Done:* `layout_spans` in otf-fonts 0.6, which T3 uses | T3 |
| 2D-Engine | A release of `raster` and `cpu` on otf-fonts 0.6. *Done:* 2D-Engine 0.3.0 reads fonts through `otf-fonts-core` 0.7, one copy with Typeset's, and records each font's face (`SceneBuilder::add_font`) | T5 |
| 2D-Engine | The CPU renderer filled an even-odd path solid across whole 256 px tiles inside it. *Done:* fixed in 0.3.0. Border rings stay one non-zero path, because the same path clips multi-coloured borders and clips are non-zero (D-73) | T4 |
| 2D-Engine | Blend modes beyond source-over (`mix-blend-*`); until then a blend mode other than `normal` is an error | T6 |
| 2D-Engine | **Compositing in sRGB, as browsers do.** The CPU renderer composites in linear light (D-71 decodes even gradient colours to it), so translucent fills come out lighter than in Chrome: white at 60 % over black is 203 in Typeset's PNG, 153 in Chrome. Solid colours, `opacity-*` and gradients to `transparent` alike; SVG and PDF output are unaffected. Needs an sRGB compositing mode for the raster output; `translucent_fills_composite_as_in_browsers` is the ignored test that tracks it | — |
| Fonts | Still open after otf-fonts 0.7, each an `ERR_TYPESET_UNSUPPORTED` until then: **(2)** alignment to the line box, for `align-top` and `align-bottom`; **(5)** a `break-spaces` mode where preserved spaces take room and wrap instead of hanging (`whitespace-break-spaces` lays out as `pre-wrap` meanwhile); **(7)** a language per span, for `lang` on an inline element (a block's `lang` is its paragraphs' language already); spacing at each line's start and end for an inline box broken across lines, for `box-decoration-clone`; and bidi isolation (UAX #9 isolates), for `dir` on an inline element. Also, from Typeset's side: an absolutely positioned box with neither `left` nor `right` takes its static position from the left even in `rtl`; `align-text-top` and `align-text-bottom` on inline text (they work on images and inline blocks), and `word-break` is the paragraph's, as `layout_spans` takes one per layout | T5 |
| 2D-Engine | **`otf-2d-engine-svg`:** a scene-to-SVG writer, the vector counterpart of `otf-pdf-write`. *Done:* on crates.io at 0.3.0 | T3b |
| 2D-Engine | Blurred shadows (T6.4) for `shadow-*`; until then `shadow-*` is an error | T3 |
| PDF | Write blend modes (`/BM`) and transparency-group flags (`/I`, `/K`); jumps to positions inside a page | T5 |
| PDF | A release on 2D-Engine 0.3 and otf-fonts 0.7. *Done:* otf-pdf 0.4.0, one copy of each with Typeset's | T5 |

## 9. Tasks

- **T0 — Repository.** Workspace, CI (fmt, clippy, test, deny, fuzz build),
  `AGENTS.md`, changelog, release tooling as in the other repos, and a golden
  image harness (reuse `otf-2d-engine-testing`, §8; it arrives with the first
  goldens in T3).
- **T1 — Tree.** `otf-typeset-tree`: node types, validation with node paths,
  limits, JSON reader.
  *Check:* fuzz target runs clean; every limit has a test.
- **T2 — Style.** Class parser, Tailwind table, theme, `style` object, variants,
  D4 errors. *Check:* every supported class matches the Tailwind v4 fixture.
  *Done:* 7,925 classes and 34 class sets match Tailwind 4.3.5's CSS and sort
  order; 51 real Tailwind classes Typeset lacks fail as unsupported.
  `tsr tailwind` regenerates the fixture, and CI checks it is current.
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
- **T7 — Agent corpus.** A committed set of templates written by AI agents
  (invoice, receipt, report, card). *Check:* no unsupported-class errors beyond
  those listed in the docs; every gap found is fixed or documented.

**Later:**
- PDF/A-3 with an attached invoice XML (Factur-X/ZUGFeRD), the second release
  after T5.
- Tagged PDF from tag meaning.
- `rowspan`.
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
