# otf-typeset-layout

Typeset layout: the box tree, and block, inline, flex, grid and table layout of styled trees with real text shaping.

```rust,no_run
use otf_typeset_layout::{Fonts, LayoutOptions, layout};
use otf_typeset_style::{Base, Media, Theme, compute};
use otf_typeset_tree::Tree;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut fonts = Fonts::new();
    fonts.add(std::fs::read("Inter.ttf")?)?;
    let tree = Tree::from_json(br##"{"type": "div", "style": {"display": "flex", "gap": 16},
        "children": [{"type": "p", "style": {"flexGrow": 1},
                      "children": [{"type": "#text", "text": "Hello"}]}]}"##)?;
    let styles = compute(&tree, &Theme::new(), Base::Browser, Media::new(600.0, 400.0))?;
    let page = layout(&tree, &styles, &fonts, &LayoutOptions::new(600.0, 400.0))?;
    // The page box holds the root's fragment, with its children inside.
    println!("{:?}", page.root.children[0].rect);
    Ok(())
}
```

Block flow with collapsing margins, inline text set by
[otf-fonts](https://crates.io/crates/otf-fonts)' rich-text layout (inline
boxes, inline blocks and images on the line), flexbox, grid, tables, and
`relative`, `absolute` and `fixed` positioning, with list
markers and either `box-sizing`, in either direction (`dir`).
`layout_pages` breaks the flow into pages: between lines (orphans and
widows), table rows and blocks, with `break-*`, repeated `thead`, `tfoot`
and `fixed` boxes, and page numbers filled in.

Part of [Typeset](https://github.com/Open-Tech-Foundation/Typeset), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
