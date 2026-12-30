# Changelog

All notable changes to the `otf-typeset` crates are documented in this file. The crates
release in lockstep: one version, one tag, one set of notes. Prefix each entry with the crate it
touches.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

## [0.3.0] - 2026-12-30

The tree, styles, layout and painting are now TreeFrame's crates. Entries below
that name otf-typeset-tree, -style, -layout or -paint are about code that is in
otf-treeframe-nodes, -style, -layout and -paint since.

### Added
- **otf-typeset:** PDF's tags come from TreeFrame's accessibility tree, so `role`
  and `aria-*` count: a `role` PDF has is that element, `aria-label` describes a
  figure, and what is `aria-hidden` is decoration.
- **otf-typeset:** `layout_pages` and `Pages`, which break a tree into pages,
  `fields`, `PAGE_NUMBER` and `PAGE_COUNT`. They were otf-typeset-layout's.
- **otf-typeset:** from TreeFrame 0.1: conic and repeating gradients, several
  backgrounds and images in `background`, gradient text (`bg-clip-text`), and
  `calc()`, `min()`, `max()` and `clamp()`, in `style` objects and classes.
- **otf-typeset:** `ImageOptions::png_compression`: the PNG compression
  level, 0 to 9, passed to Pixels. A lower one is faster and the file
  larger; the pixels are the same. The default stays at 7. A level out of
  range is `ERR_TREEFRAME_INVALID`.
- **otf-typeset:** tagged PDF. Headings, paragraphs, lists, tables with
  header scopes and spans, figures with their `alt`, links and other
  languages are elements of the document's structure, in the order of the
  tree whatever is painted first; backgrounds, borders, shadows and what
  repeats on later pages are artifacts. Glyphs carry the text they were
  shaped from.
- **otf-typeset:** `PdfOptions::profile` and `PdfProfile`: PDF/UA-1, and
  PDF/A-1a, 1b, 2a, 2b, 2u, 3a, 3b and 3u. What breaks a rule is an error
  naming the node, such as an `img` without `alt`; `validate` finds what does
  not depend on the drawing. `tsr verapdf`, also in CI, has veraPDF check
  the output.
- `tsr bench`: times Typeset against react-pdf, Satori and Takumi on the same
  templates ([bench/](bench)), and writes the README's speed table.
- **otf-typeset-tree, otf-typeset-style, otf-typeset-layout, otf-typeset:**
  `CancelToken`, and `cancel` on every options type, to stop a render from
  another thread. It is checked between nodes and pages and gives
  `ERR_TREEFRAME_CANCELLED` (`ErrorCode::Cancelled`), whatever else is wrong
  with a tree cancelled before it starts.
- **otf-typeset-tree:** `alt` on `img` and `svg`, and `scope` on `th`
  (`HeaderScope`).
- **otf-typeset-layout:** `TextSpan::text` (the text node a span is from),
  `Fragment::repeated` and `node_paths`.
- **otf-typeset-style, otf-typeset-layout, otf-typeset:**
  `box-decoration-clone` (`boxDecorationBreak: "clone"`). A span that wraps
  has its border, padding, rounded corners and background on every line's
  piece, and a box a page break cuts has them on every page's; both make
  room for them. A sliced span's gradient now runs over all its pieces, as
  in browsers, not over each.
- **otf-typeset-layout:** `lang` and `dir` on inline elements. `lang` goes
  to Fonts with the element's text, for its glyphs, line breaks and case;
  `dir` isolates the text (HTML's `[dir] { unicode-bidi: isolate }`), so it
  does not reorder what is around it. Both were errors.
- **otf-typeset-style, otf-typeset-layout, otf-typeset:** compositing, in
  PNG, SVG and PDF, each class checked against Tailwind 4.3.5 and the
  drawing against Chrome:
  - `mix-blend-*`, `bg-blend-*` (`backgroundBlendMode`) and `isolate`;
  - `mask-*` (`maskImage` and its longhands): linear and radial gradients,
    the sides' (`mask-t-from-*` …), and images by their key in the
    resources, `mask-[url(key)]`;
  - `drop-shadow-*` (`filter`) and `text-shadow-*` (`textShadow`).

  `opacity-*` and the rest also apply to inline elements, as one group;
  opacity there was ignored. New goldens: `blend-modes`, `masks`,
  `cast-shadows`.
- **otf-typeset-tree, otf-typeset-style, otf-typeset-layout, otf-typeset:**
  tables take `rowSpan` (0 to 65534; 0 is to the end of the row group) and
  `caption`, with `caption-top`, `caption-bottom` (`captionSide`) and
  `table-caption`. Rows share the height a spanning cell needs as in
  Chrome, stay on one page when they fit, and a caption stays with its
  table. New golden: `tables`.
- `tsr chrome:check`, also in CI: every golden document as HTML with the
  pinned Tailwind, rendered by Chrome, must match its golden within
  tolerance. New golden: `inline-boxes`.
- **otf-typeset, otf-typeset-style, otf-typeset-layout:** box shadows and
  rings, in PNG, SVG and PDF. `box-shadow` in `style` objects takes a CSS
  list, outer and `inset`, and the classes `shadow-*` (sizes, `shadow-[…]`,
  colours, `/opacity`), `inset-shadow-*`, `ring-*`, `ring-inset`,
  `ring-offset-*` and `inset-ring-*` compose into it as in Tailwind 4.3.5,
  checked class by class. The first shadow is on top; all follow the box's
  corners; an outer one shows only outside the box, and stops where a line
  or page break cuts it, as in Chrome. A shadow without blur, such as a
  ring, is a path in every format; a blurred one is a filter in SVG and a
  150 dpi soft mask in PDF, coarser past 4 million samples. The theme gains
  `--shadow-*` and `--inset-shadow-*`; `ComputedStyle` gains `box_shadow`.
  `shadow-inherit` and the other `-inherit` colours are errors with a hint,
  as is `outline-*`, which now points to `ring-*`.
- **otf-typeset:** new goldens `shadow-card` (`shadow-md`, coloured shadows
  and rings; also checked as SVG and PDF) and `inset-shadows`, tests that
  `validate` and every render refuse the same shadows, and both pages as
  fuzz seeds.

### Fixed

- **otf-typeset-paint, otf-typeset:** an inline block, image or icon in an
  inline element with a background shows: it is painted whole, over the
  element's background and borders, as in browsers. It was painted under
  them. New goldens `span-blocks`, `span-images` and `span-icons`, also
  compared with Chrome.
- **otf-typeset-paint, otf-typeset:** in tagged PDF, a positioned, translucent
  or turned element in a table's repeated `thead` or `tfoot` is read once, as
  the rest of the header is. It was content on every page, so a screen reader
  read it again on each.
- **otf-typeset-layout, otf-typeset-paint, otf-typeset:** tables are where
  Chrome puts them (measured on 1,500 random ones):
  - automatic columns share width as Chromium shares it: a `colSpan` cell's
    need goes to its columns by what each lacks, not in equal parts, and
    percentages come before widths, and widths before the rest;
  - with collapsed borders, a cell reaches the middle of the lines around it
    and has half of its own widest one on each side, where every line took
    the room of its widest border along the whole table;
  - in right-to-left tables, cells' left and right collapsed borders were
    swapped;
  - collapsed lines are drawn on whole pixels, not blurred over two, and
    where two cross, the narrower ends at the wider;
  - on later pages, the line under a repeated `thead` no longer covers its
    last pixel, so rows there are half a line lower.

  Goldens changed: `tables` (columns and lines), `report` (sharp column
  lines), `statement-page-1` (sharp row lines), `statement-page-2` and
  `statement-pages` (also rows 1 px lower on later pages).
- **otf-typeset-layout, otf-typeset:** `add_font` takes WOFF and WOFF2, as its
  documentation said; it refused them.
- Fuzzing: only 4% of the `render` target's inputs were read as a tree and
  0.4% rendered, so its clean runs said little about layout. Both targets now
  edit their inputs as trees, with every class the Tailwind fixture has and
  every new feature: about 75% of `render`'s and 40% of `json`'s inputs are
  rendered. `tsr fuzz` prints each target's share and fails under 20%.
- **otf-typeset-style:** a bare number for `zIndex` in a `style` object is a
  number, as in React; it was read as px and refused.
- **otf-typeset-layout, otf-typeset:** tables, each as in Chrome:
  - a table taller than its rows shares the rest in proportion to their
    heights, and leaves rows with a `height` alone; it was shared equally;
  - backgrounds of rows and row groups show behind cells only, not in the
    `border-spacing` between them;
  - with collapsed borders of different widths on one line, backgrounds
    reach the line, which left a gap, and the widest is on top. Goldens
    changed, by up to 3 of 255 levels under the row lines:
    `statement-page-1`, `statement-page-2`, `statement-pages`;
  - columns that only a `colSpan` makes take no width or spacing, so
    `colSpan: 1000` works in a table of three columns.
- **otf-typeset-layout:** a `tr`, `thead`, `tbody` or `tfoot` outside a
  table is an error; its content was dropped in silence.
- **otf-typeset-layout:** a character only a bundled font has (`✓`) no
  longer puts the text after it in the bundled font when `font-family`
  names no added font. Added fonts always come first.
- **otf-typeset:** gradients to a corner (`bg-linear-to-br`) in a box that
  is not square run at the angle CSS gives them: the halfway colour passes
  through the two other corners. Golden changed: `social-card`.
- **otf-typeset-layout:** grids follow `justify-content` and
  `align-content` (`justify-*`, `content-*`), which they ignored: `auto`
  tracks always stretched into the free space, and other tracks stayed at
  the start. A grid's `min-height` now counts as room for its rows, for
  `fr` and `auto` rows and for alignment. No golden changed.
- **otf-typeset-layout:** in a right-to-left paragraph, an inline element's
  left and right padding, border and margin were swapped.
- **otf-typeset:** `validate` finds an image `quality` out of range, and
  `render_image` stops at it before drawing.
- `tsr reference` runs again: it set its environment variable in a way the
  task runner does not read.

### Changed
- **otf-typeset:** a conic gradient, as a background or a mask, is an
  `ERR_TREEFRAME_UNSUPPORTED` at its node in PDF, which has none. `validate`
  reports each one under `PdfOptions`; `render_pdf` stops before layout.
- **otf-typeset (breaking):** built on TreeFrame 0.1, which has the tree, styles,
  layout and painting that began here. otf-typeset-tree, -style and -layout are
  no longer released: use otf-treeframe-nodes, -style and -layout.
  - Error codes are TreeFrame's. `Error` has `code_name()` for the code as
    written.

    | Was | Is |
    | --- | --- |
    | `ERR_TYPESET_UNSUPPORTED` | `ERR_TREEFRAME_UNSUPPORTED` |
    | `ERR_TYPESET_INVALID` | `ERR_TREEFRAME_INVALID` |
    | `ERR_TYPESET_CANCELLED` | `ERR_TREEFRAME_CANCELLED` |
    | `ERR_TYPESET_LIMIT` | `ERR_TREEFRAME_LIMIT`; over `max_pages` it stays `ERR_TYPESET_LIMIT` |
  - `Tree`, `Error` and `Limit` are otf-typeset's own types; `Tree` derefs to
    TreeFrame's.
- **otf-typeset (breaking):** Fonts 0.12, 2D-Engine 0.9, Pixels 0.12 and PDF 0.9
  (were 0.9, 0.6, 0.9 and 0.6), whose types are in the API.
- **otf-typeset:** output that changes with TreeFrame, each file closer to
  Chrome's than before or as the CSS specification asks:
  - text, and what is on its lines, is on whole pixels in every line, not only
    under `line-height: normal`: it moves up or down by less than a pixel;
  - what is below a line of only an image or a box is 3 px higher;
  - the gap beside a repeated `thead` or `tfoot` has the table's
    `border-spacing`;
  - dashed borders have whole dashes, the same at every corner.

  Goldens changed: all but `browser-defaults`, `icons`, `scheme-card-dark`,
  `scheme-card-light` and `side-breaks`.
- `docs/SUPPORTED.md` says that an `img` or `svg` without `alt` is an error under
  PDF/UA-1, which `validate` reports at its node.
- x86-64 needs x86-64-v3, which includes AVX2 (Intel Core from 2013, AMD from
  2015), as the organisation's Code Policy sets out; any 64-bit ARM processor is
  supported. Build x86-64 programs with `-C target-cpu=x86-64-v3`.
- The Tailwind fixture and `tsr tailwind:check` are TreeFrame's, as is
  `tsr paint:deps`. The fuzz targets take their classes from
  `docs/supported.json`.
- **otf-typeset-layout:** `text-transform` uses ICU's case mappings
  (`icu_casemap`), in each element's language: Turkish and Azerbaijani `i`,
  Lithuanian dots, Greek capitals without accents and final sigma, Dutch
  `IJ`, `ß` to `SS`. A word that crosses elements is one word, for
  `capitalize` too, where browsers treat each element's text alone.
  `capitalize` no longer capitalizes the `t` of `don't`.
- **otf-typeset, otf-typeset-layout, otf-typeset-style (breaking):**
  2D-Engine 0.6, otf-fonts 0.9.1, otf-pixels 0.9 and otf-pdf 0.6 (were 0.3,
  0.7, 0.7 and 0.4), whose types are in the API: `render_scenes` returns
  2D-Engine 0.6 scenes. A build holds one copy of each. No golden changed.
- **otf-typeset-layout:** inline boxes are laid out as Fonts' `InlineBox`es,
  so they nest to any depth, and `InlinePiece`s come from its line
  fragments: a box bidi reordering pulls apart has a piece for each part.
- **otf-typeset:** every scene composites in gamma-encoded sRGB, as CSS
  specifies and browsers do (`BlendSpace::Srgb`), where it was linear light:
  white at 60 % over black is 153 in a PNG, not 203, and anti-aliased text
  has a browser's weight. `DecodedImage::pixels` are premultiplied in
  encoded values to match, and so is an 8-bit target the scenes from
  `render_scenes` are drawn to; the images Typeset writes keep straight
  alpha. Every golden is closer to Chrome's rendering of the same page as
  SVG. Changed goldens, all of them: `a3-landscape`, `article`, `badge`,
  `browser-defaults`, `certificate`, `icons`, `invoice`,
  `radial-gradients` (which also has a translucent fade again), `report`,
  `scheme-card-dark`, `scheme-card-light`, `side-breaks`, `social-card`,
  `statement-page-1`, `statement-page-2`, `statement-page-40` and
  `statement-pages`.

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
