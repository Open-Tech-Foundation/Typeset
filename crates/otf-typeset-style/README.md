# otf-typeset-style

Typeset styling: the Tailwind v4 class parser and table, the theme, and computed styles.

```rust
use otf_typeset_style::{compute, Media, Theme};
use otf_typeset_tree::Tree;

fn main() -> Result<(), otf_typeset_tree::Error> {
    let tree = Tree::from_json(br#"{"type": "div", "className": "p-4 md:p-8 text-sm"}"#)?;
    // An A4 page is 794 px wide, so `md:` (768 px) applies.
    let styles = compute(&tree, &Theme::new(), Media::new(794.0, 1123.0))?;
    assert_eq!(styles.get(0).unwrap().padding_top, otf_typeset_style::Length::Px(32.0));
    Ok(())
}
```

Classes follow Tailwind 4.3.5, checked against a fixture of the CSS Tailwind
generates. Anything unsupported is an error, never dropped.

Part of [Typeset](https://github.com/Open-Tech-Foundation/Typeset), an [Open Tech Foundation](https://opentechf.org/) project. Licensed under Apache-2.0.
