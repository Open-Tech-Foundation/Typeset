# Changelog

All notable changes to the `otf-typeset` crates are documented in this file. The crates
release in lockstep: one version, one tag, one set of notes. Prefix each entry with the crate it
touches.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-22

### Added
- **otf-typeset:** `PageSize`, with the CSS Paged Media 3 §7.1 keywords
  (`A5`, `A4`, `A3`, `B5`, `B4`, `JisB5`, `JisB4`, `Letter`, `Legal`,
  `Ledger`) at their spec sizes, and `PageSize::custom(width, height,
  unit)` in `Unit::Px`, `Pt`, `Mm` or `In`; a `(width, height)` pair is a
  size in CSS px. `PdfOptions`, `ImageOptions`, `SvgOptions` and
  `PageOptions` gain `landscape()` and `portrait()`, both idempotent.
  `PdfOptions::a4()` and `letter()` stay as shortcuts. A page side that
  is zero, negative or not finite is `ERR_TYPESET_INVALID` from every
  render function (only `render_image` checked it before). New golden:
  `a3-landscape`.
- **otf-typeset-tree:** the tags `section`, `article`, `header`, `footer`,
  `nav`, `main`, `aside`, `figure`, `figcaption`, `blockquote`, `address`
  and `mark`. `a href` also takes `mailto:` and `tel:` URLs, checked for
  shape (RFC 6068 addresses and `?name=value` headers; RFC 3966 global
  numbers, or local ones with `phone-context`); a malformed one is
  `ERR_TYPESET_INVALID`, another scheme still `ERR_TYPESET_UNSUPPORTED`.
- **otf-typeset-style:** the new tags take the HTML spec's UA styles under
  preflight: the sectioning and grouping tags are blocks with no margin,
  `address` is italic and `mark` is black on yellow. `display` in `style`
  objects and the classes `table`, `table-header-group`,
  `table-row-group`, `table-footer-group`, `table-row` and `table-cell`
  make tables of any element (`table-caption`, `table-column`,
  `table-column-group` and `inline-table` stay unsupported). Radial
  gradients: `bg-radial`, `bg-radial/srgb`, `bg-radial/oklab` and
  `bg-radial-[…]` with any shape, size and `at` position, with the
  `from/via/to-*` stops, checked against Tailwind 4.3.5 like every class,
  and `radial-gradient()` in `style` objects. `bg-conic` stays
  unsupported.
- **otf-typeset:** radial gradients are drawn in images, SVG and PDF,
  ellipses included, with stops past 100% growing the shape. `PdfOptions`
  gains `subject` and `keywords`; `mailto:` and `tel:` links are written
  as URI links. A `bundled-fonts` feature, on by default, compiles in
  otf-fonts-bundled's Noto Sans and symbol subsets (OFL-1.1, allowed in
  `deny.toml` for that crate only): they set text when no font was added
  and draw characters the added fonts lack, and never win over an added
  font, even for a `font-family` that names "Noto Sans".
  `Fonts::set_bundled` turns them off. New goldens: `radial-gradients`
  and `article`; no existing golden changed.

- **otf-typeset:** `validate(tree, resources, options)` lists every
  problem rendering would stop at before layout, in document order:
  option checks (scale, page size, output pixels, margins), each class
  (in the order written), `style` property, SVG attribute and breakpoint,
  then each image. It runs the same checks as rendering, in the same
  order, so its first diagnostic is the error `render_*` returns, and an
  empty list means rendering gets to layout. `validate_json` also gives
  the reader's error for JSON. A `Diagnostic` has a stable `code`, the
  node `path`, the `subject` at fault (class, property, tag or
  attribute), `message`, `hint` and `limit`, and `to_json` /
  `list_to_json`. `ValidateOptions` comes from any options type.
- **otf-typeset, otf-typeset-layout:** `validate` also reports what
  layout checks before measuring: misplaced table content and dashed or
  dotted collapsed borders, an inline element's `lang` or `dir` that
  differs from its paragraph's, `align-top`, `align-bottom`,
  `align-text-top`/`-bottom` on text and nested `align-middle` on inline
  boxes, `mix-blend-*`, SVG paint and paths, images without the `raster`
  feature, and text with no font. Layout makes the same checks first,
  through `otf_typeset_layout::check`'s code, so render errors stay the
  first diagnostic. Only more pages than `max_pages` and an `#id` link to
  no page are left to rendering. `otf_typeset_style::compute_checked`
  computes styles without what failed, for checking past it.
- **otf-typeset-tree, otf-typeset-style:** a hint table for every known
  gap: tags and attributes (`otf_typeset_tree::gaps`), classes, variants,
  `style` properties and what only layout refuses
  (`otf_typeset_style::gaps`), such as floats → `flex`, `shadow-*` → not
  yet supported, `col-start-*` → place in source order,
  `box-decoration-clone` → not supported, `hover:` → not interactive.
  Every `Error` gains `subject()` and `hint()`, and displays the hint
  (`… at div > p[2]. Hint: …`): render errors carry them too, layout and
  paint refusals included. Every class Tailwind 4.3.5 has and Typeset
  refuses has a hint.
- **otf-typeset:** `reference::supported()`, what Typeset supports as data
  (tags, classes by group, variants, `style` properties, page sizes,
  limits and gaps with hints), built by asking the class parser itself.
  `docs/SUPPORTED.md` (written for people and AI agents),
  `docs/supported.json` (for build-time checks) and
  `docs/tree.schema.json` are generated from it; `tsr reference` writes
  them, and `tsr ci` fails when they are out of date. `tsr
  reference:tailwind` (in CI) checks every class the reference lists is
  one Tailwind generates.
- **otf-typeset-tree:** `json_schema()`, a JSON Schema (2020-12) for the
  input tree built from the tag and shape tables; a test reads every
  property it declares back through the reader. `SHAPE_NAMES` lists the
  SVG elements.
- **otf-typeset-style:** `check(tree, theme, base, media)`, every problem
  `compute` would stop at; `reference::check_class` for one class.

- **otf-typeset, otf-typeset-style:** Tailwind is an optional layer over a
  CSS core. `Base` picks the styles tags start from, on all four option
  types (`base(Base)`): `Base::Browser`, the HTML spec's stylesheet, or
  `Base::Tailwind`, preflight on top. A `tailwind` feature, on by default,
  gates `className`, the class table and the default theme; without it a
  `className` is `ERR_TYPESET_UNSUPPORTED` with a hint, and the tree and
  its `style` objects work in full. `tsr test:css` (in `tsr ci`, and its
  own CI job) builds and tests that. New golden: `browser-defaults`; no
  existing golden changed.
- **otf-typeset, otf-typeset-style:** a colour scheme, CSS's
  `prefers-color-scheme`: `color_scheme(ColorScheme)` on all four option
  types and on `Media`, `Light` by default. Tailwind's `dark:` classes
  apply when it is `Dark`, combined with other variants too
  (`md:dark:`, `print:dark:`). It changes no colour by itself, the image
  background included. `hover:`, `focus:` and the like stay errors with
  hints. New goldens: `scheme-card-light` and `scheme-card-dark`.
- **otf-typeset-style, otf-typeset-layout:** list markers: `display:
  list-item`, `list-style-type` (`disc`, `circle`, `square`, `decimal`,
  `lower-` and `upper-alpha`, `-latin` and `-roman`, `none`) and the
  `list-style` shorthand, with the classes `list-disc`, `list-decimal`,
  `list-none`, `list-outside` and `list-item`. `Fragment` gains `marker`.
  `list-style-position: inside` stays unsupported. `box-sizing:
  content-box` and `border-box`, with `box-border` and `box-content`.

### Changed
- **otf-typeset (breaking):** the default base is `Base::Browser`, so a
  tree of `style` objects looks like plain HTML. Templates written with
  Tailwind's classes need `.base(Base::Tailwind)` on their options to
  render as before.
- **otf-typeset-style (breaking):** `compute` takes a `Base` after the
  theme. A border's initial value is CSS's `medium none` under
  `Base::Browser`: a style alone draws 3 px, a width alone nothing.
- **otf-typeset-layout:** `line-height: normal` rounds each font's ascent,
  descent and line gap to whole pixels, as Chromium does
  (`SimpleFontData::PlatformInit`), so text set with it takes the height
  it has in a browser. Set line heights, which every Tailwind text class
  and `Base::Tailwind` give, are unchanged. Changed golden:
  `browser-defaults`.
- **otf-typeset-style:** under `Base::Browser`, a `font-family` of exactly
  `monospace` (`code` and `pre` have it) starts from 13 px, as in Chrome
  and Firefox. A size that follows its parent's scales with it (`code` in
  an `h1` is 26 px); one set in `px` or `rem` does not.
- **otf-typeset-layout:** `mix-blend-*` other than `normal` is refused on
  every element with a box, inline ones included, when the box tree is
  built; inline boxes ignored it before. Text with no font is one error
  for the document, with no node path.
- **otf-typeset-tree:** errors' hints move from the message into
  `hint()`: `property "class" on <p> (use "className")` is now
  `property "class" on <p>`, with the hint "Use `className`.", and so for
  `caption`, `col`, `colgroup` and `rowSpan`.
- **otf-typeset:** image errors name the `img` by its path. A bad page
  size in `render_image` gives the same message as the other render
  functions.
- **otf-typeset:** `PdfOptions::new`, `ImageOptions::new`,
  `SvgOptions::new` and `PageOptions::new` take one size: a `PageSize`, or
  a `(width, height)` pair in CSS px. `new(1200.0, 630.0)` becomes
  `new((1200.0, 630.0))`.

### Fixed
- **otf-typeset-style:** `th` takes a `text-align` set on an ancestor, as
  in browsers, and is centred only when there is none.
- **otf-typeset-style:** classes Tailwind 4.3.5 does not generate are
  refused, as D4 says: `h-*`, `min-h-*`, `max-h-*` and `size-*` with the
  container scale (`h-md`; it is for widths only), `basis-min`,
  `basis-max`, `basis-fit`, `basis-screen`, `size-screen`, and
  `font-weight-*` (which set the font family to a weight). The generated
  reference's check against Tailwind found them.
- **otf-typeset-style:** a gradient with no `in` now blends in Oklab, as
  CSS Images 4 says, unless every colour is sRGB-interpolating (hex,
  named, `rgb()`, `hsl()`, `hwb()`, `transparent`, `currentcolor`; CSS
  Color 4 §13.3); it blended in sRGB before. Tailwind's own gradient
  classes always say `in oklab`, so they are unchanged.

## [0.1.0] - 2026-12-16

### Added
- **otf-typeset:** `render_pdf` and `PdfOptions` (docs/PLAN.md T5): the
  tree on as many pages as it needs, written through otf-pdf 0.4. Page
  size, margins (`Sides`) and `max_pages` are options, with `a4` and
  `letter` presets; fonts go in once with `add_font`, and PNG and upright
  JPEG images pass through as their files. `a href` becomes a link, to a
  URL or to the position of the element with that `id` (a jump to an id
  no page shows is `ERR_TYPESET_INVALID`); h1–h6 become nested bookmarks;
  `title` and `author` go in the document info, and the root's `lang` is
  the document language. The same input writes the same bytes. Behind the
  `pdf` feature, on by default. `PageOptions` gains `margins` and
  `max_pages`, and `render_scenes` now gives one scene per page.
  Checked by a 40-page statement (four goldens: `statement-pages`, an
  overview of every page, and `statement-page-1`, `-2` and `-40`), whose
  text reads back through otf-pdf in order on every page, and by the
  invoice and report as PDF. The render fuzz target also paginates and
  writes PDF.
- **otf-typeset-layout:** pagination: `layout_pages` and `Pages`. Blocks
  break between lines with `orphans` and `widows` (2 by default), headings
  keep with what follows, `break-before`, `break-after` and `break-inside`
  work, table rows break between rows with `thead` and `tfoot` repeated and
  a row kept whole unless taller than a page, flex columns break between
  items and a flex row moves whole. A box cut by a break loses its border,
  radius and padding at the cut and runs to the page area's foot, as Chrome
  draws it. `fixed` boxes repeat on every page, placed on the whole sheet;
  `<PageNumber/>` and `<PageCount/>` are filled in after pagination, and in
  a `fixed` box show each page's own number. `LayoutOptions::margins`;
  `Page::area`; `Fragment::{fixed, cut_before, cut_after}`;
  `Text::{lines, placeholders}`.
- **otf-typeset-layout:** breaks to a side. `break-*-left`, `-right`, and
  `recto` or `verso` in `style` objects add a blank page when the next
  page would be on the other side; recto is right left to right and left
  under `dir="rtl"`. A side asked for before the first box makes the first
  page that side, with no blank page before it, as CSS Paged Media 3 §3.3
  ("Page Progression") requires. Blank pages carry the `fixed` boxes, and count for page
  numbers and `max_pages`. Checked by the `side-breaks` golden, a booklet
  in spreads, and by reading its PDF back.
- **otf-typeset-style:** `orphans` and `widows` in `style` objects
  (inherited, whole numbers from 1). `recto` and `verso` for
  `break-before` and `break-after` in `style` objects (Tailwind has no
  class for them). `box-decoration-break`: `box-decoration-slice` and
  `slice` are accepted; `box-decoration-clone` and `clone` are
  `ERR_TYPESET_UNSUPPORTED`, with the reason.
- **otf-typeset-tree:** `Limit::Pages` (`max_pages`).
- **release:** the crates are ready for 0.1.0. Each package holds only its
  sources, README, LICENSE and NOTICE (no tests, goldens, fixtures or
  fonts); descriptions say what 0.1.0 does (SVG and images; PDF next). A
  top-level README example renders a card to PNG and SVG; the readme check
  fails if it drifts from otf-typeset's, which is compiled as a doctest.
  `tsr publish:dry-run` packages and verifies tree, style, layout and
  otf-typeset in order. otf-typeset's docs list its features, and build
  without warnings under every combination.
- **otf-typeset:** `render_svg` and `SvgOptions` (docs/PLAN.md T3b): one
  page as an SVG 1.1 document through `otf-2d-engine-svg`, in CSS px,
  text as glyph outlines (no font needed), images as `data:` URIs (a PNG
  or upright JPEG source as it came, others as PNG), no background, the
  same bytes every time; an optional prefix for the IDs it makes up.
  Behind the `svg` feature, on by default. Checked by `tsr svg:check` (a
  CI job): every golden document validates against the SVG 1.1 DTD, and
  Chrome's rendering of it matches the PNG golden (on average within
  1.5 %). `DecodedImage::file` keeps a PNG or upright JPEG source for
  vector output. Pages are scenes in `SceneUnit::Pixel`.
- **otf-typeset-layout:** table layout (docs/PLAN.md T4): `table`,
  `thead`, `tbody`, `tfoot`, `tr`, `td`, `th`, and `colSpan`. Automatic
  column widths from the cells' min- and max-content widths (a cell's
  `width` holds its column; spanning cells widen theirs); `table-fixed`
  takes the first row's widths. An `auto`-width table shrinks to its
  columns, and no table is narrower than their min-content. Collapsing
  borders, merged per CSS 2 §17.6.2.1 (widest, then style, then cell over
  row over group over table), so `border-b` on a `tr` draws its line, and
  the separate model with `border-spacing`. The header group lays out
  first and the footer group last; cells stretch to their row and place
  their content by `vertical-align`. Columns run right to left in `rtl`.
  A `tr` directly in a `table` gets an implied `tbody`, as HTML's parser
  gives it. Text, blocks or cells where a table part belongs, and dashed or
  dotted collapsed borders, are `ERR_TYPESET_UNSUPPORTED`. Collapsed outer
  borders lie wholly inside the table's box, as Chrome and Firefox draw
  them. `Content::TableBorders`
  and `TableBorder` carry the collapsed lines.
- **otf-typeset-tree:** `rowSpan` (or `rowspan`), `caption`, `col` and
  `colgroup` are `ERR_TYPESET_UNSUPPORTED` with a message saying table row
  spans, captions or columns are not supported yet.
- **otf-typeset-layout:** a bad `fill`, `stroke` or path `d` in an `svg`
  is an `ERR_TYPESET_INVALID` with the path of the shape it is on, such as
  `svg > g[1] > circle[2]`; it was found only when painting, without a
  path.
- **otf-typeset-style:** `border-collapse`, `border-separate`,
  `border-spacing-*` (`-x`, `-y`, arbitrary), `table-auto` and
  `table-fixed`, and the `border-collapse`, `border-spacing` and
  `table-layout` properties. Tables take the browser's 2 px spacing and
  preflight's `border-collapse: collapse` and inherited border colour;
  row groups and rows `vertical-align: middle`, cells their row's.
  Checked against the Tailwind fixture.
- **otf-typeset:** collapsed table borders paint over the cells, solid or
  double. New goldens: `invoice`, `report` and `icons` (a sheet of Lucide
  icons), the T4 check.
- **otf-typeset-layout:** grid layout (docs/PLAN.md T4): explicit tracks
  of lengths, percentages, `fr`, `auto`, `min-content`, `max-content`
  and `minmax()`, implicit `auto` tracks, gaps, column and row spans
  (`col-span-*`, `row-span-*`, `-full`), items placed in order (row flow,
  sparse). Track sizing follows CSS Grid §11–12 (intrinsic
  contributions, growth to limits, `fr`, stretched `auto` tracks); items
  stretch to their row unless sized, and take `items-*` and `self-*`.
  Columns run right to left in `rtl`. Grids measure for shrink-to-fit.
- **otf-typeset-style:** `row-span-*` and `grid-row`.
- **otf-typeset:** inline SVG (docs/PLAN.md T4). An `svg` is a replaced
  box like `img`: its `width` and `height` attributes, or its `viewBox`
  ratio (filling the line with only a `viewBox`, 300 × 150 with neither),
  size it, and its `viewBox` maps into the content box
  (`xMidYMid meet`), clipped to it. Shapes fill (non-zero) and then stroke
  with what they inherit from their groups and the `svg`, stroke widths in
  user units. Every icon of Lucide 1.92.0 renders, checked by a test over
  a generated fixture (`tsr lucide`, `tsr lucide:check`; Lucide is ISC,
  its licence beside the fixture).
- **otf-typeset-style:** `fill-*` and `stroke-*` (colours, `none`,
  `current`, widths `stroke-0` up and `stroke-[…]`), and the `fill`,
  `stroke` and `stroke-width` properties, inherited. An `svg`'s
  `fill`, `stroke`, `stroke-width`, `width` and `height` attributes apply
  under every class. `svg_paint` reads an SVG paint. Checked against the
  Tailwind fixture.
- **otf-typeset-tree:** `ellipse` in `svg` (`ShapeKind::Ellipse`,
  `Shape::ellipse`), which 20 Lucide icons use.
- **otf-typeset-tree:** `dir` (`Dir::Ltr`, `Rtl`, `Auto`) and `lang` (a
  BCP 47 tag, checked for shape by `is_language_tag`) on every element, in
  JSON and as builder methods, and `Tree::lang`, the root's language (the
  document's).
- **otf-typeset-style:** `dir` sets CSS `direction` (`Direction`), inherited;
  `dir="auto"` takes the first strong character of the text inside,
  skipping nodes with their own `dir`. The `rtl:` and `ltr:` variants,
  `text-start` and `text-end` (`TextAlign::Start` and `End`; `start` is
  now the initial value). Logical classes (`ps-*`, `pe-*`, `ms-*`,
  `me-*`, `border-s*`, `border-e*`, `rounded-s*`, `rounded-e*`,
  `space-x-*`, `divide-x-*`) swap left and right in right-to-left
  elements. `Styles::lang` gives each node's inherited language. Checked
  against the Tailwind fixture.
- **otf-typeset-layout:** paragraphs take their block's direction and
  language (as otf-fonts' paragraph language, and for Turkish and
  Azerbaijani `uppercase`, `lowercase` and `capitalize`). In right-to-left
  containers a fixed-width block sits at the right (CSS 2 §10.3.3), flex
  rows run right to left and flex columns align to the right. An inline
  element whose `lang` or direction differs from its paragraph's is
  `ERR_TYPESET_UNSUPPORTED` (otf-fonts has one language per paragraph and
  no bidi isolation).
- **otf-typeset-style, otf-typeset:** `border-double` and
  `divide-double` (two lines, each a third of the width; under 3 px it
  draws solid, as in Chrome; it mixes with other styles per side), and
  `decoration-*`: colour (`decoration-red-500`, `/50`, `[#…]`), thickness
  (`decoration-0` to `-8`, `auto`, `from-font`, `[…]`, percentages of 1em)
  and style (`solid`, `double`, `dotted`, `dashed`, `wavy`), each drawn in
  the decorating box's values. All checked against the Tailwind fixture.
- **otf-typeset:** `z-index` (`z-*`, `-z-*`, `z-auto`, `z-[…]`, `zIndex`
  in `style`) and CSS stacking contexts: the page, positioned boxes and
  flex items with a `z-index`, and boxes with opacity below 1, a transform
  or a blend mode. Each paints its negative `z-index` contexts, its
  in-flow content, its positioned boxes and `z-index` 0 or `auto`
  contexts in document order, then positive ones, lowest first.
  Positioned boxes paint with their context, not their parent, so a
  `z-10` badge rises above a later sibling's box, under its containing
  blocks' clips.
- **otf-typeset-style:** `vertical-align` (`align-baseline`, `align-top`,
  `align-middle`, `align-bottom`, `align-text-top`, `align-text-bottom`,
  `align-sub`, `align-super`, `align-[…]`), checked against the Tailwind
  fixture. Images and inline SVG default to `middle`, as in preflight.
- **otf-typeset-layout:** `vertical-align` through otf-fonts 0.7's baseline
  shift, on text spans and on images and inline blocks: `sub` and `super`
  (Chromium's offsets, from the parent's font size), `middle`, lengths and
  percentages of the box's own line height, added up through nested inline
  boxes from each parent's baseline; lines grow to fit. `text-top` and
  `text-bottom` on images and inline blocks. `top` and `bottom`, and
  `text-top` and `text-bottom` on inline text, are
  `ERR_TYPESET_UNSUPPORTED`.
- **otf-typeset-layout:** margin, border and padding on inline elements
  (`<span class="px-2 border">`) become otf-fonts' inline edges: no line
  break parts an edge from its text, a wrapped box has its start edge on
  its first line and its end edge on its last, and `InlineBox::pieces`
  gives each line's border box from the edges the line reports. Nested
  boxes share one edge, outermost first. An empty inline box keeps its
  edges.
- **otf-typeset-layout:** `position: relative` on inline elements moves
  their text when painted (`TextSpan::offset`, `InlineBox::offset`)
  without moving the line, as in CSS.
- **otf-typeset-style:** `word-break` (`break-all`, `break-keep`,
  `break-normal`), checked against the Tailwind fixture; layout passes it
  to otf-fonts' `word_break`.
- **otf-typeset-tree:** `<sub>` and `<sup>`, styled as Tailwind's preflight
  styles them (75% font, `line-height: 0`, moved by `position: relative`),
  so they shift without growing the line.
- The text-fit check (`crates/otf-typeset-layout/tests/text_fit.rs`): mixed
  sizes with `leading-*`, bold and coloured runs, links, an inline icon,
  `truncate` and `line-clamp-2`, `whitespace-pre-wrap`, `tracking-wide`,
  `uppercase` and Hebrew inside English, through `layout_spans`, against
  what CSS specifies.

### Changed
- **otf-typeset-layout:** the crate docs describe grid, tables, inline SVG
  and `layout_pages`, which they still called coming.
- **ci:** `actions/setup-node` v7.
- **docs:** the top-level README follows the other Open Tech Foundation
  projects' layout: why Typeset, a comparison with Satori and react-pdf in
  which every entry links to their own documentation, what it does,
  install and features, crates, docs and tasks.
- **otf-typeset:** `render_scenes` gives one scene per page; `Painted` and
  the one-page `paint` are gone (pages are painted through one font and
  image registry, shared by every page of a document).
- **build:** otf-pdf 0.4.0 for `render_pdf`. Its Brotli decoder (through
  otf-compress) brings `alloc-no-stdlib`, under BSD-3-Clause; `deny.toml`
  allows that licence for that one crate, as Fonts does.
- **build:** 2D-Engine 0.3.0 (`draw`, `geom`, `color`, `scene`, `cpu`),
  the golden harness pinned to its release commit. 2D-Engine now reads
  fonts through `otf-fonts-core` 0.7, Typeset's own copy, so a face is
  parsed once. Each font is recorded with the scene
  (`SceneBuilder::add_font`) before its first glyph run, and the renderer
  checks it is lent the same face.
- **otf-typeset:** border rings are one non-zero path for fill and clip;
  the note blaming the CPU renderer's even-odd fill (fixed in 2D-Engine
  0.3) is gone. No golden changes.
- **otf-typeset-tree:** the default `max_depth` is 128 (it was 256), so
  layout at the default fits a 2 MiB thread stack in a release build.
  Callers that need deeper trees raise it and give layout a bigger stack.
- Depends on otf-fonts 0.7 from crates.io. A span's line box now comes
  from its first font, as in browsers: a Hebrew fallback in a `leading-6`
  paragraph keeps the line at exactly 24 px.
- **otf-typeset:** inline boxes paint as CSS's `box-decoration-break:
  slice`: left border and corners only on the line with the box's start,
  right ones only on the line with its end.

### Fixed
- **otf-typeset-layout:** in `flex-row-reverse`, `flex-col-reverse` and
  `flex-wrap-reverse` containers an item's start margin is the one on the
  axis's start side (`mr-*` in a reversed row), not always left or top.
- **otf-typeset:** an inline box's background no longer covers its
  margins.
- **otf-typeset-layout:** paragraphs are left to right, as CSS's
  `direction` is by default; a paragraph that began with Hebrew or Arabic
  was laid out right to left.
- **otf-typeset:** single pages as images (docs/PLAN.md T3). `render_image`
  lays a `Tree` out on one page, paints it and encodes it as PNG, JPEG,
  WebP, AVIF or raw RGBA, at any device-pixel `scale`, on a background
  (white by default) or transparent. `render_scenes` gives the page as a
  2D-Engine `Scene` with the faces and decoded images it draws. `Resources`
  holds fonts, images by key and the theme. Painting covers backgrounds,
  linear gradients (blended in Oklab, as Tailwind asks), solid, dashed and
  dotted borders, rounded corners, `overflow-hidden` clips, opacity,
  `rotate`, `scale` and `translate`, images with `object-fit`, and text with
  underlines and line-throughs. Images decode through otf-pixels; the
  `raster` feature (default) brings it and the CPU renderer. Limits:
  `max_image_pixels` (decoded images) and `max_output_pixels`.
- **otf-typeset-layout:** layout on one page (T3). The box tree with
  anonymous blocks; block flow with collapsing margins (siblings, parent and
  first or last child, empty boxes), auto margins, `min-`/`max-` sizes and
  `border-box` sizing; inline text through otf-fonts 0.6's `layout_spans`,
  with inline boxes' padding, borders and backgrounds, inline blocks and
  images on the line, white-space collapsing, `text-transform`,
  `line-clamp`, `truncate` and `break-words`; flexbox (direction, wrap,
  grow, shrink, basis, gaps, `justify-*`, `align-*`, auto margins, baseline
  alignment, the automatic minimum size); `relative`, `absolute` and `fixed`
  positioning; images keep their aspect ratio. `Fonts` matches families,
  weights and styles in the caller's fonts, using a variable font's axes or
  synthesising bold and italic. Grid, tables and inline SVG are
  `ERR_TYPESET_UNSUPPORTED` until T4.
- **otf-typeset-tree:** `Limit::ImagePixels` and `Limit::OutputPixels`, for
  the render options' limits.
- **otf-typeset-style:** `Color::is_transparent`.
- Golden images for a social card, a badge and a certificate, compared byte
  for byte through `otf-2d-engine-testing`, a git dev-dependency pinned to a
  2D-Engine commit (`OTF_BLESS=1` rewrites them).
- A `render` fuzz target: hostile JSON through styles, layout and painting.
- The READMEs' examples run as doctests.
- **otf-typeset-style:** styling (docs/PLAN.md T2). `compute` gives every
  non-text node of a `Tree` its `ComputedStyle`: inherited values, tag
  defaults (Tailwind's preflight on the browser's), the `space-*` and
  `divide-*` rules a parent sets on its children, the node's classes in the
  order Tailwind's CSS would have them, then its `style` object. `em`, `%`
  font sizes, `vw` and `vh` resolve to px; `currentcolor`, `inherit`,
  `bolder` and `lighter` resolve too. The Tailwind v4 subset of §4, with
  arbitrary values (`w-[120px]`), `/` opacity modifiers, negatives and
  fractions. `sm:` to `2xl:` apply against the page width given in `Media`;
  `print:` always applies. `Theme` holds Tailwind 4.3.5's defaults and takes
  overrides (`--color-brand`, `--spacing`, `--breakpoint-md`, fonts), as
  `@theme` does. Any other class, variant or `style` property is an
  `ERR_TYPESET_UNSUPPORTED` error with the node's path. Colours parse
  through `otf-2d-engine-draw` 0.2.
- A Tailwind fixture (`crates/otf-typeset-style/tests/fixtures/tailwind.json`),
  generated from the pinned Tailwind release by `tsr tailwind`; the unit
  tests check every class against it, and a CI job checks it is current.
- **otf-typeset-tree:** the input tree (docs/PLAN.md T1), the contract
  ES-Runtime and Rust callers build. Four node kinds (`Element` for the 31
  tags, `Text` with `PageNumber` and `PageCount` placeholders, `Image`,
  `Vector` for inline SVG with `path`, `rect`, `circle`, `line`, `polyline`,
  `polygon` and `g`), with builders. `Tree` checks every tree, however it was
  built: unique ids, `#id` links that land, `https://` URLs only, no children
  on `br` and `hr`, `colSpan` from 1 to 1000, finite numbers. The first
  problem is an `Error` with an `ERR_TYPESET_*` code and the node's path
  (`div#invoice > p[2]`); nothing unsupported is dropped silently.
  `Tree::from_json` reads JSON with Typeset's own strict reader. `Limits`
  bound input bytes, JSON values, depth, nodes and text bytes, each with a
  default and an error that names it. Reading and checking use heap stacks,
  not recursion, so no input can overflow the call stack.
- A `json` fuzz target (`tsr fuzz`) and its CI job.
- The repository (docs/PLAN.md T0, first part): a Cargo workspace with three empty
  crates, `otf-typeset-style`, `otf-typeset-layout` and `otf-typeset`; lint policy,
  `rustfmt`, `clippy` and `cargo deny` configuration; `tsr` tasks; CI and release
  workflows; `AGENTS.md`; and the plan in `docs/PLAN.md`.
