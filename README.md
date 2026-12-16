# Typeset

Lay out JSX with Tailwind classes into SVGs and images in pure Rust, built for untrusted input. PDF comes next.

You describe a page as a tree of elements, with the Tailwind classes you would
write for a browser; Typeset lays it out the way the browser would and draws
it. The tree comes as JSON (what a JSX runtime produces) or is built in Rust.

```rust,no_run
use otf_typeset::{ImageOptions, Resources, SvgOptions, Tree, render_image, render_svg};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Fonts come from you: there are no system fonts and none bundled.
    let mut resources = Resources::new();
    resources.add_font(std::fs::read("Inter.ttf")?)?;

    let card = Tree::from_json(br##"{"type": "div",
        "className": "flex h-full flex-col justify-between bg-linear-to-br from-indigo-600 to-purple-700 p-16 text-white",
        "children": [
          {"type": "p", "className": "text-2xl font-semibold uppercase tracking-wide",
           "children": [{"type": "#text", "text": "Open Tech Foundation"}]},
          {"type": "h1", "className": "text-7xl font-bold",
           "children": [{"type": "#text", "text": "Hello, Typeset"}]}]}"##)?;

    // A 1200 × 630 social card, as PNG and as SVG.
    let png = render_image(&card, &resources, &ImageOptions::new(1200.0, 630.0))?;
    std::fs::write("card.png", png)?;
    let svg = render_svg(&card, &resources, &SvgOptions::new(1200.0, 630.0))?;
    std::fs::write("card.svg", svg)?;
    Ok(())
}
```

## What it does

- **Layout:** block flow, inline text with real shaping, bidi and line
  breaking, flexbox, grid, tables, and `relative`, `absolute` and `fixed`
  positioning, in left-to-right and right-to-left (`dir`, `rtl:`).
- **Style:** Tailwind 4.3.5 classes, checked against the CSS Tailwind itself
  generates, with breakpoints, theme overrides and `style` objects.
- **Drawing:** borders (solid, dashed, dotted, double), rounded corners,
  gradients, opacity, transforms, images with `object-fit`, and inline SVG
  (every Lucide icon renders).
- **Output:** PNG, JPEG, WebP or AVIF through
  [otf-pixels](https://crates.io/crates/otf-pixels); SVG 1.1 with text as
  outlines, so it needs no font.
- **Untrusted input:** limits on input size, depth, nodes and pixels; no
  unsafe code; anything unsupported is an error that names the node, never
  silently dropped.

## Crates

| Crate | What it holds |
|---|---|
| [otf-typeset](https://crates.io/crates/otf-typeset) | `render_image`, `render_svg`, `render_scenes`: start here |
| [otf-typeset-layout](https://crates.io/crates/otf-typeset-layout) | The box tree and layout |
| [otf-typeset-style](https://crates.io/crates/otf-typeset-style) | Tailwind classes to computed styles |
| [otf-typeset-tree](https://crates.io/crates/otf-typeset-tree) | The input tree, its JSON reader and limits |

The plan, with what comes next, is in [docs/PLAN.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/PLAN.md).

Part of the [Open Tech Foundation](https://opentechf.org/). Licensed under Apache-2.0.
