# Changelog

All notable changes to the `otf-typeset` crates are documented in this file. The crates
release in lockstep: one version, one tag, one set of notes. Prefix each entry with the crate it
touches.
Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/).

## [Unreleased]

### Added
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
