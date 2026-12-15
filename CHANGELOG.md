# Changelog

All notable changes to the `otf-typeset` crates are documented in this file. The crates
release in lockstep: one version, one tag, one set of notes. Prefix each entry with the crate it
touches.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

### Added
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
