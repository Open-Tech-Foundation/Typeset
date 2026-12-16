# otf-typeset

Lay out a tree of boxes and text, styled with Tailwind classes, into PDF, SVG and PNG, JPEG, WebP or AVIF images. Pure Rust, no unsafe, built for untrusted input.

```rust,no_run
use otf_typeset::{ImageOptions, Resources, SvgOptions, Tree, render_image, render_svg};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Your fonts set the text; the bundled Noto Sans only fills gaps.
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
    let png = render_image(&card, &resources, &ImageOptions::new((1200.0, 630.0)))?;
    std::fs::write("card.png", png)?;
    let svg = render_svg(&card, &resources, &SvgOptions::new((1200.0, 630.0)))?;
    std::fs::write("card.svg", svg)?;
    Ok(())
}
```

Text, block and inline boxes, flexbox, grid, tables, `relative`,
`absolute` and `fixed` positioning, images with `object-fit`, inline SVG,
borders (solid, dashed, dotted, double), rounded corners, linear
gradients, opacity and transforms are drawn. `render_pdf` breaks the tree
into as many pages as it needs and writes a PDF, with links, bookmarks from
headings, title, author and language; `render_image` writes PNG, JPEG,
WebP or AVIF, or raw RGBA; `render_svg` writes an SVG 1.1 document, text as
outlines and images inline; `render_scenes` gives the 2D-Engine scene of
each page for callers that draw it themselves. What is not supported is an
error that names the node, never dropped
([docs/PLAN.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/PLAN.md)).

Typeset never reads system fonts, and the fonts you add always win. The
default `bundled-fonts` feature compiles in Noto Sans and symbol subsets
(SIL Open Font License 1.1; ship its text, in `otf-fonts-bundled`'s
`fonts/OFL.txt`, with your binary), which set text only when you add no
font and draw the characters yours lack. Images are decoded by [otf-pixels](https://crates.io/crates/otf-pixels)
and drawn by [otf-2d-engine-cpu](https://crates.io/crates/otf-2d-engine-cpu);
SVG is written by [otf-2d-engine-svg](https://crates.io/crates/otf-2d-engine-svg),
PDF by [otf-pdf](https://crates.io/crates/otf-pdf).

Part of [Typeset](https://github.com/Open-Tech-Foundation/Typeset), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
