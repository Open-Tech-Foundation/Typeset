# otf-typeset

Lay out a tree of HTML-like tags, styled with CSS properties or Tailwind classes, into PDF, SVG and PNG, JPEG, WebP or AVIF images. Pure Rust, no unsafe, built for untrusted input.

```rust,no_run
use otf_typeset::{ImageOptions, Resources, SvgOptions, Tree, render_image, render_svg};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Your fonts set the text; the bundled Noto Sans only fills gaps.
    let mut resources = Resources::new();
    resources.add_font(std::fs::read("Inter.ttf")?)?;

    let card = Tree::from_json(br##"{"type": "div",
        "style": {"display": "flex", "flexDirection": "column", "justifyContent": "space-between",
                  "boxSizing": "border-box", "height": "100%", "padding": 64, "color": "white",
                  "backgroundImage": "linear-gradient(to bottom right, #4f39f6, #8200db)"},
        "children": [
          {"type": "p", "style": {"margin": 0, "fontSize": 24, "letterSpacing": 1},
           "children": [{"type": "#text", "text": "Open Tech Foundation"}]},
          {"type": "h1", "style": {"margin": 0, "fontSize": 72},
           "children": [{"type": "#text", "text": "Hello, Typeset"}]}]}"##)?;

    // A 1200 × 630 social card, as PNG and as SVG.
    let png = render_image(&card, &resources, &ImageOptions::new((1200.0, 630.0)))?;
    std::fs::write("card.png", png)?;
    let svg = render_svg(&card, &resources, &SvgOptions::new((1200.0, 630.0)))?;
    std::fs::write("card.svg", svg)?;
    Ok(())
}
```

Prefer Tailwind? The same tree takes its classes in `className`, over
Tailwind's own resets:

```rust,ignore
let card = Tree::from_json(br##"{"type": "div",
    "className": "flex h-full flex-col justify-between bg-indigo-600 p-16 text-white",
    "children": [{"type": "h1", "className": "text-7xl font-bold",
                  "children": [{"type": "#text", "text": "Hello, Typeset"}]}]}"##)?;
let options = ImageOptions::new((1200.0, 630.0)).base(Base::Tailwind);
```

Text, block and inline boxes, flexbox, grid, tables, `relative`,
`absolute` and `fixed` positioning, images with `object-fit`, inline SVG,
borders (solid, dashed, dotted, double), rounded corners, linear
gradients, shadows, masks, blend modes, opacity and transforms are drawn. `render_pdf` breaks the tree
into as many pages as it needs and writes a PDF, with links, bookmarks from
headings, title, author and language, tagged for screen readers and, if
asked, held to PDF/UA-1 and PDF/A; `render_image` writes PNG, JPEG,
WebP or AVIF, or raw RGBA; `render_svg` writes an SVG 1.1 document, text as
outlines and images inline; `render_scenes` gives the 2D-Engine scene of
each page for callers that draw it themselves. What is not supported is an
error that names the node, never dropped
([docs/PLAN.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/PLAN.md)).

Tags start from a base stylesheet: `Base::Browser` (the default) is plain
HTML, with large bold headings, margins, list markers and blue links;
`Base::Tailwind` adds Tailwind's preflight, which its classes are written
for. `style` objects set CSS properties over it. The `tailwind` feature, on by
default, adds `className`; without it a `className` is an error.

Typeset never reads system fonts, and the fonts you add always win. The
default `bundled-fonts` feature compiles in Noto Sans and symbol subsets
(SIL Open Font License 1.1; ship its text, in `otf-fonts-bundled`'s
`fonts/OFL.txt`, with your binary), which set text only when you add no
font and draw the characters yours lack. Images are decoded by [otf-pixels](https://crates.io/crates/otf-pixels)
and drawn by [otf-2d-engine-cpu](https://crates.io/crates/otf-2d-engine-cpu);
SVG is written by [otf-2d-engine-svg](https://crates.io/crates/otf-2d-engine-svg),
PDF by [otf-pdf](https://crates.io/crates/otf-pdf).

Requires Rust 1.98.1+ and a modern CPU: x86-64-v3 (with AVX2) or 64-bit ARM
([more](https://github.com/Open-Tech-Foundation/Typeset#requirements)).

Part of [Typeset](https://github.com/Open-Tech-Foundation/Typeset), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
