# otf-typeset

Lay out a tree of boxes and text, styled with Tailwind classes, into PDF, SVG and raster pages. Pure Rust, no unsafe.

```rust,no_run
use otf_typeset::{ImageFormat, ImageOptions, Resources, Tree, render_image};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut resources = Resources::new();
    resources.add_font(std::fs::read("Inter.ttf")?)?;
    resources.add_image("logo.png", std::fs::read("logo.png")?);

    let tree = Tree::from_json(br##"{"type": "div",
        "className": "flex h-full items-center gap-6 bg-slate-900 p-16 text-white",
        "children": [
          {"type": "img", "src": "logo.png", "className": "h-24 w-24 rounded-full"},
          {"type": "h1", "className": "text-6xl font-bold",
           "children": [{"type": "#text", "text": "Hello"}]}]}"##)?;

    // A 1200 × 630 social card, at twice the pixels for sharp screens.
    let options = ImageOptions::new(1200.0, 630.0).scale(2.0).format(ImageFormat::Png);
    std::fs::write("card.png", render_image(&tree, &resources, &options)?)?;
    Ok(())
}
```

Text, block and inline boxes, flexbox, grid, tables, `relative`,
`absolute` and `fixed` positioning, images with `object-fit`, inline SVG,
borders (solid, dashed, dotted, double), rounded corners, linear
gradients, opacity and transforms are drawn. `render_image` writes PNG,
JPEG, WebP or AVIF, or raw RGBA; `render_svg` writes an SVG 1.1 document,
text as outlines and images inline; `render_scenes` gives the 2D-Engine
scene for callers that draw it themselves. Pages and PDF are on the way
([docs/PLAN.md](https://github.com/Open-Tech-Foundation/Typeset/blob/main/docs/PLAN.md));
what is not supported is an error that names the node, never dropped.

Fonts come only from the caller: there are no system fonts and none
bundled. Images are decoded by [otf-pixels](https://crates.io/crates/otf-pixels)
and drawn by [otf-2d-engine-cpu](https://crates.io/crates/otf-2d-engine-cpu);
SVG is written by [otf-2d-engine-svg](https://crates.io/crates/otf-2d-engine-svg).

Part of [Typeset](https://github.com/Open-Tech-Foundation/Typeset), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
