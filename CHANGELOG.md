# Changelog

All notable changes to the `otf-typeset` crates are documented in this file. The crates
release in lockstep: one version, one tag, one set of notes. Prefix each entry with the crate it
touches.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

### Added
- **otf-typeset-style:** `vertical-align` (`align-baseline`, `align-top`,
  `align-middle`, `align-bottom`, `align-text-top`, `align-text-bottom`,
  `align-sub`, `align-super`, `align-[…]`), checked against the Tailwind
  fixture. Images and inline SVG default to `middle`, as in preflight.
- **otf-typeset-layout:** images and inline blocks on a line follow their
  `vertical-align`: `middle` on the parent's x-height, `text-top`,
  `text-bottom`, `sub` and `super` (Chromium's shifts) and lengths.
  `top` and `bottom`, and any alignment on a non-atomic inline box, are
  `ERR_TYPESET_UNSUPPORTED`: otf-fonts' `layout_spans` cannot express them.
- The text-fit check (`crates/otf-typeset-layout/tests/text_fit.rs`): mixed
  sizes with `leading-*`, bold and coloured runs, links, an inline icon,
  `truncate` and `line-clamp-2`, `whitespace-pre-wrap`, `tracking-wide`,
  `uppercase` and Hebrew inside English, through `layout_spans`, against
  what CSS specifies.

### Fixed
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
